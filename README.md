# Sims 3 in Bevy

A standalone reimplementation of The Sims 3 in Rust and [Bevy](https://bevyengine.org), running
on the data of an installed copy of the game (base game plus any expansions and stuff packs).

Everything is converted **once, up front** into a local cache of GPU-ready assets
(block-compressed DDS textures, pre-decoded meshes, packed world data), so the game itself
loads a town in well under a second and never touches the original packages while playing.

## Running

```sh
# 1. Convert the installation (≈1 minute the first time; later runs only redo what changed)
cargo run --release -p s3bake -- --all-worlds
#    the install defaults to S:\Games\Sims 3\The Sims 3;
#    use --data <path> or SIMS3_DATA=<path> for another location

# 2. Play
cargo run --release -p sims3
```

The cache lives in `baked/` (or `SIMS3_CACHE`). If the cache is missing, the game converts on
its first run instead. Once converted, every cached world stays playable even when the
installation is unreachable.

## What's in it

- **Towns**: all installed worlds (Sunset Valley, Twinbrook, Bridgeport, Appaloosa Plains,
  Moonlight Falls, Starlight Shores, Sims University, Isla Paradiso, Oasis Landing and the
  World Adventures destinations Shang Simla, Al Simhara and Champs Les Sims) with their
  terrain paint, the game's own terrain colour and shadow maps,
  roads with markings, water, placed objects and SpeedTree trees. Up close (within 70 metres,
  dithering away beyond) a tree is grown as the game grows it, from its species' own SpeedTree
  parameters (`SPT2`): the trunk upright, each branch level spread along its parent between its
  first and last, as many as its frequency on the longest, turned round by the golden angle, at
  its start angle, as long and as thick as its length and radius curves have it, bent by its
  gravity and disturbed, forking where the trunk forks, the frond level drawn as the species'
  fronds and the leaves as cards from its composite map, turned to the view as SpeedTree's are;
  fitted to its billboard's outline, so it's the tree its pictures show from afar. It sways in
  the wind, the higher the more, its leaves fluttering; its leaves turn and fall through fall,
  leaving the branches and twigs bare through winter; and trees bought for a lot are grown the
  same. Leafy bushes are grown too, within 60 metres (swapped at once, small as they are, and
  shaded by their pictures' shadows), as wide as their bounds; grasses, reeds and fronds keep their
  crossed pictures (`TREE_LOOK=<metres>[,<pitch>][,plants]`, `NO_GROWN=1` tests). Further off, trees are drawn from their own 360°
  billboard pictures (each tree turned to the view, showing the side of it that's seen, lit as
  a rounded crown the way the game's leaves are, bright on the sun's side and shaded on the
  far side and underneath, close up drawn in with leaves where the picture would blur, and
  casting its own outline as a shadow), under a sky made from the game's own sky textures: drifting clouds from
  its cloud noise, the sun's halo, the moon and the night's stars, coloured through the day.
- **Houses**: every lot's real walls (with door and window openings) and floors in the very
  wallpapers, sidings, tiles, carpets and paving the builders chose — the game's texture
  recipes (complates) re-rendered from each lot's designs — plus foundations (as tall as the
  lot makes them: the Goths' manor stands high on its slope), every storey where the game has it
  (houses with or without foundations, garages beside them, split-levels out over a hillside
  as Cormorant's, basements: storey 0 below the ground floor, its stairs, walls and rooms, the
  ground open over it to look in, Page Down to it; a hillside house's walk-out lower floor dug
  into the slope, as the Wolffs' garage and den, likewise; Isla Paradiso's houseboats afloat,
  their decks walked on over the water, a hull down from the deck's edge), staircases built
  from the game's
  own stair pieces and railings (as wide as the builders made them; spiral staircases climbed and
  descended with the game's own clips, the Sim onto the step at its foot or its top as its
  routing slots have it, round and up or down, and off at the other end), and the house's own
  furniture; the ground never shows through a floor; nearby lots are shown in full detail with
  the game's roofs, distant ones as the game's pre-rendered imposters. Better than the game's
  engine allowed: the household's own house stays itself (walls up, roof on) out to 260 m
  rather than turning to its low imposter at 75, and the street round it (the nearest sixteen
  lots, further round as the camera draws back) with it; the imposters' ground on a sloping
  lot stays ground (whatever follows the ground picture's plan of the lot, however high: not
  shards of it over the terrain), and every cut-out (the imposters' fences and
  railings, real ones, leaves; a bike's spokes, composited from its patterns as any object's
  designed texture is) is drawn from a copy of its texture with the colour bled under
  the cut-away part and fresh mipmaps, so far off they thin out instead of turning to thick
  black lines; leaves and imposters are cut out with alpha to coverage, soft-edged up close.
- **Sims**: Create-a-Sim from real CAS parts (browsed as the game's own style pictures), with
  human traits restricted to the original age groups in CAS, random generation, birthdays
  and Mid-Life Crisis, with conflicts taken from the original exclusion groups; changing to
  a younger age replaces traits no longer available. The game's own traits picker serves Create
  a Sim, the Mid-Life Crisis reward (every trait chosen again) and a child's or teen's birthday
  (the trait their new age brings chosen, their others kept). Besides the base game's 64, the
  expansions' 37 human traits (Shy, Irresistible, Socially Awkward, Nurturing, Loves the Cold
  and the Heat, Cat and Dog Person, Animal Lover, Eccentric, Dramatic, Brooding...) with their
  ages and exclusion groups; their effects where ours reach: the Shy warm to people more slowly
  till they're friends, the Nurturing faster to the young, the Irresistible stir romance twice
  as fast, the Socially Awkward say the wrong thing a quarter of the time, those who love the
  cold or the heat take half as long to feel it, and pet people enjoy their animals more; the
  game's rules and topics weigh them all. With
  favourites (a food from the game's recipes, a music, a colour, each picked by the game's own
  pictures; a favourite meal is an amazing one, and their favourite music playing nearby is
  enjoyed; shown on the Simology tab and kept in saves), clothes chosen for each of the game's
  outfits (everyday, formal, sleepwear, athletic and swimwear: the wardrobe's clothes of each
  kind, the Sim shown dressed in the one being chosen, and worn when they change into it; kept
  in saves), each item in any of the game's colourways for it (its presets, rendered from
  their patterns and colours: the swatch row under the styles, as the game's; kept in saves)
  and, in Create a Style, with any colour of the palette on each of its colour channels
  (solid colours and patterned fabrics alike; the picker in place of the list, as the game's;
  the item rendered afresh from its pattern with those colours, from the installed game, in
  the background; kept in saves), skin tones, hair colours and animation clips, and what the
  household's Sims are to each other (roommates, spouses, partners, siblings, parent and
  child, as fits their ages: they start married, family or at least friends, and in the family
  tree); the game's three Simlish voices to choose from (each heard as it's picked; taking a
  trait, the Sim says the game's line for it; the town's Sims keep their own); a Face tab with
  the game's eye colours (its iris drawn in the colour, as the game does; babies get a
  parent's eyes) and its beards (full ones drawn as hair is; goatees, chinstraps and the like
  painted onto the face; all in the Sim's hair colour), glasses, lipsticks and eye shadows
  (town Sims wear them now and then too). Every Sim's face has its own shape, as the game's
  face sliders make them: jaw, chin, mouth, eyes, brows, nose, cheeks and head leaning one way
  or the other (the game's own bone adjustments per age and sex), sculpted on the Face tab
  slider by slider, part by part (head, eyes, nose, mouth; the camera closes in on the face),
  kept in saves, and handed down (a baby's face somewhere between their parents'), with the game's body-shape
  morphs (weight and fitness sliders; town Sims keep their builds, working out firms Sims up);
  needs (falling as the game's `Motives` tuning has them: hunger, bladder and energy by the band
  they're in, slowing as they run low; social and hygiene steadily; fun only down to nothing;
  sleep as the game has Sims take it: to bed of their own accord when sleepy (energy down to
  −60) or at bedtime (eight hours before getting up, at six or their job level's wake-up time)
  once energy's down to 50, and naps of two hours only when sleepy and still ten hours or more
  from getting up;
  and met as each object's class is tuned in the game's interaction tuning: a cheap TV's 25 fun
  an hour against a wall TV's 80, a simple shower's 260 hygiene against a good one's 800, a
  bath's fun, a toilet's relief, a bed's energy by its own multiplier from a trash-heap cot's
  0.8 to a luxury bed's 1.4; Sims weigh it choosing what to use),
  moods, skills (learned in the game's skill points: each skill's points for each level from
  its `Skills` table, and each pastime's points an hour from its interaction tuning: an hour
  at the piano 420, at the easel 430, the workout bench 1014, the telescope 800, a jog 600;
  a repair or upgrade the object's own tuning; study at work the career's tone; more in a
  good mood, as the game's), careers, relationships, autonomy, social interactions; children,
  teens, adults and elders who grow up and grow old (birthdays, new traits, passing away). A
  birthday cake baked at the fridge (§20) lets someone grow up there and then: they blow out
  the candles with the game's animation, the household cheers, and the cake is cut for
  everyone.
- **Gardening** from the game's plant and produce tables: households start with a few seeds
  and buy more at the grocery store (rarer ones as their skill grows); seeds are planted
  anywhere outdoors on the home lot in the game's garden soil and grow (the game's bush, vine
  or tree) while kept watered and weeded, then bear tomatoes, apples, onions, garlic... to
  harvest into the gardener's inventory, to sell or eat. Planting, watering (with the watering can), weeding and harvesting use
  the game's gardening animations and teach Gardening. Stale harvest/weeding requests grant
  no duplicate rewards; failed plant creation retains the seed. Green-thumbed Sims tend their plants
  on their own. Each plant has the game's quality, Horrifying to Perfect: it improves while
  watered and weeded (faster for a skilled gardener) and suffers when neglected, and its
  produce sells at the game's multiplier for its quality (up to four times for Perfect). A
  garden sprinkler, turned on, runs for two hours watering the plants in its reach (its dome
  of spray from the game's model, and droplets), and Sims play in it while it runs, with the
  game's animations.
  Seeds are found too: lying about Central Park at the game's seed spawners (common ones, now
  and then an uncommon or rare one, at their tuned odds), and in the mausoleum's catacombs (any
  rarity). Any but a common one is unknown till planted ("Unknown Special Seed"). The special
  plants are the game's: the **Life Plant** (its Lifefruit, eaten, gives a day more before
  growing older, an elder a day more of life), the **Flame Plant** (a Flame Fruit carried keeps
  a Sim Cozy), the **Death Flower Bush** (its Death Flower, carried, is taken by the Grim Reaper
  in its bearer's stead: they're spared) and the **Money Tree** (its money bags, a harvest
  cycle's worth by the tree's quality, §100 to §1900, and the tree better for each harvest).
  `--do "Garden <plant>"` plants one and `GARDEN_GROWN=1` grows it at once (tests).
  A grown plant can be *Viewed* (the game's `ViewPlant`, grown or bearing): a look at it, and
  tears of joy at a fine one, a recoil at one of the bottom three qualities (`QualityLevel`
  under 0.3: the game's `JoyousCrying` and `Repel` reactions). `VIEW_PLANT=fine|poor` (tests).
  From Gardening 3 a plant's *Fertilize ›* lists the produce and fish carried that the game
  gives a fertilizer value, each with how good it is by its quality (the game's picker's Deadly,
  Neutral, Nice, Great, Excellent or Outstanding), and *Fertilize Garden with Best Fertilizers*
  (the game's `FertilizeAll`) digs in the best one carried (never a deadly one) and goes on to
  the nearest plant still wanting it, plant after plant, till the garden's done or the
  fertilizer's gone (the game's "...has used every fertilizer in his inventory but there are
  still plants to left to fertilize."). `FERTILIZE_TEST=1|menu` (tests).
  **Ambrosia**, as the game's: a Sim who's mastered Cooking, Gardening and Fishing learns it,
  and makes it of a Lifefruit and a Deathfish (neither to be bought), set out a single
  serving for whoever's to eat it. Eaten, it's a Divine Meal (the game's moodlet, a week) and
  the years fall away to the start of the eater's stage of life (a tenth kept); left out at
  night, a ghost of the household drifts over, eats it and is alive again, back in the
  household. `GRAVE=1` puts a grave by the selected Sim (a test).
  Perfect produce counts towards The Perfect Garden lifetime wish. The garden is kept in
  saves.
- **Breakdowns**: showers, baths, sinks, TVs, computers and stereos break now and then with
  use (toilets clog), less often the better they are; Sims repair them with the game's own
  repair animations, learning Handiness (handy and neat Sims do it on their own), or the
  repairman can be phoned: he pulls up in the game's handyman pickup, in his overalls, fixes
  each broken thing in turn with the same animations (the household leaves the repairs to
  him), and is paid §75 and §25 a fix. Handy teens and up can upgrade appliances too ("Upgrade
  ›", with the same animations, building Handiness), each named as the game's
  `UpgradableComponent` names it ("Upgrade: Unbreakable", "Upgrade: Self-Cleaning"...) and at
  its tuned level: Boost Channels for the TV, Improve Speakers for the stereo and Improved
  Graphics for the computer (half as much again of the fun they give), Improve Meal Quality for
  the stove, Silent Running for the dishwasher, Faster Cooking for the microwave (its cook
  speed's 8 to the usual 6), Improved Crushing for the trash compactor (twice as much in it), a
  Clean Polymer Injection System for the washing machine (fresh clothes half again as long),
  Auto Water for a sprinkler (on at five each morning for an hour, not with snow on the ground),
  Wire House With Speakers for the stereo (heard all through the house, its music enjoyed
  anywhere about it), Fireproof, Auto Light and Change Fire Color, and Unbreakable at 6.
  Things break and are repaired as the game tunes each kind (its `RepairableComponent` values
  for every class: a TV unbreakable for two days new or fixed, then 6% a use and 3% more each
  break; a repair's time from its longest at no Handiness to its shortest at the repair's
  complexity). Electronics can shock the unskilled at their own odds (a cheap stereo half the
  time, a computer hardly ever), surely one still singed or standing in a puddle, never the
  Handy, the pregnant or an Electrician; upgrades are kept in saves. Fishing trips teach Fishing
  and bring back a catch to sell.
- **Chatting online** at a computer (the game's `ChatRandom`): with someone of the town (new
  to the household's Sims, else someone known; never a grown-up and a child who don't know each
  other), getting on better every forty minutes of it (their talk warmer, the computers'
  tuning), and every hour and a half to two something learned about them, one of their traits;
  good for Social and fun as the game's.
  *Chat... ›* picks whom (the game's `ChatSpecific`): someone they know who isn't there or of
  the household.
- **The computer and the traits**, as the game's: a Genius can Solve Hard Problems (two hours
  of Logic; three times in five solved, for a prize of §50 to §225, in the game's words); a
  Workaholic can phone to Check Up On Work, and half the time there's something to be getting on
  with: two hours to start four hours' Work on Job-Related Issues at the computer, for 4
  performance; a Computer Whiz can Hack from nine at night till seven (§8-23 a quarter hour,
  now and then four times that, and a 2% chance each half hour of a counter-virus breaking the
  computer: the game's tuning) and Overclock a computer (an hour: a chance in four it breaks, one
  in four nothing, else better graphics or unbreakable); a Workaholic can Work from Home out of
  work hours (the computer's own performance an hour: 3, 4 or 5 by how good it is, paid for the
  hours); a Bookworm can Join the Book Club (§250 for life, kept in saves), and every
  Monday a book they haven't got comes in the mail for each member, onto the shelves.
- **Forums, blogs and coupons at the computer**, as the game's `Computer`: the Grumpy, the Evil,
  the Mean-Spirited and the Rebellious "Troll On Forum" (fun 15 an hour), the Inappropriate
  "Make Inappropriate Forum Post" (fun 10), teens and up, Technophobes never, typing till the
  post's done (each ten minutes a chance in three and a third, `kLengthVariance`): posted, they
  Fight the Power and are told "Check back later to see if anyone has responded to your forum
  posting." Half the posts draw a reply three to twenty-four hours on (the XML's
  `kMinimumTimeToResponse`, `kAverageTimeToExpire`); the rest expire after a day, and every post's
  gone after two. With posts out, "Check For Responses" reads the replies one by one, ten minutes
  each (Fiendishly Delighted: "Your forum post got a reply:" and a stranger's words, the game's
  `PostResponseTroll0`... a man's or a woman's, signed with a name of the town's), or finds them
  still waiting ("No one has replied to your forum posting yet. Better check back later."), or
  all expired (Disappointed, its −15 for a day). A Frugal Sim can "Find Coupons" where the town
  has a grocery or a bookstore (each ten minutes a chance in five of one, two at most), and
  anyone teen and up can "Blog" (fun 10 an hour, Writing 350). The notices' cards grow for
  their paragraphs. The posts are kept in saves. `FORUMS_TEST=troll|inappropriate|check|
  coupons|blog|menu`, `FORUMS_POSTS=<n>`, `FORUMS_REPLIED=1` (tests).
- **Writing novels** by the game's Writing tuning: at a computer, "Write Novel" offers the
  genres the Sim has opened up (Fiction and Non-Fiction to start; Sci-Fi, Trashy, Drama,
  Humor, Mystery and Romance with skill — sooner for the good-humoured and hopeless romantics;
  Children's with painting too; Satire, Fantasy, Vaudeville and the Masterpiece after enough
  books of others), or carries on with the book under way. Pages go by at the Sim's writing
  speed (bookworms and skilled writers faster) with a little pay for partial work; a finished
  book gets one of the game's titles, turns out a flop, a success, a hit or a best seller, and
  pays royalties at noon each week, six times. The Skills tab shows the book under way, books
  written and the week's royalties. Kept in saves.
- **Chess at the table, alone or with someone**, as the game's `ChessTable`: it's played from
  the dining chairs set either side of it (the game's slots: white's before it, black's behind;
  with none, "Must have a chair to use."), sitting down and pulling up to the board. "Practice
  Chess" alone, or "Play Chess With..." anyone about (both go, a chair each); someone at the
  table alone is joined ("Play Chess With Bella Goth"), by free will too. A move every twelve
  minutes or so, white first, each side's from its own side of the board, the other now and
  then reacting; five moves in it's decided by the game's scores (Logic, a Genius better, the
  Absent-Minded worse, luck either way): the winner's win, the loser's applause (a friend) or
  knocked-over king, the board cleared and set up again, and the next game. A game with
  someone is twice the fun and the Logic (three times against a Grand Master) and a little
  liking. "Watch Chess Match" stands others beside the table until they've had their fill or
  the game's over, cheering a winner they like. `CHESS_WATCH=1` sends someone to watch the
  first game going (`fond`: fond of both players; a test).
- **Ranked chess** by the game's Logic tuning: "Play a Ranked Match" at a chess table pits the
  Sim against an opponent of their rank (stronger each rank), won by Logic and a little luck;
  wins lift them from Unranked through Apprentice, Tenderfoot, Journeyman and Instructor to
  Grand Master. The record shows under Logic in the Skills tab and is saved.
- **Telescopes**: *Search Galaxy*, as the game's: every hour to three something's seen, and the
  first time and three times in four after, it's new: mostly a star (its colour, kind and size
  likelier the nearer their difficulty to the Sim's Logic), now and then a satellite, comet,
  moon, planet or galaxy, one time in a thousand a black hole (§10,000). The player names it,
  the Holmberg-Weidler Astronomical Society pays the game's tuned value (half again to a
  Celestial Explorer), and the search is over; otherwise one found before is spotted again.
  The town's discoveries are kept in saves and counted in the finder's skill journal.
- **Skill journals**: clicking a skill in the Skills tab opens its journal, with what the Sim
  has done with it (hours of strength training and cardio, friends and best friends, jokes
  that landed, dishes prepared and recipes known, fish caught and kinds of fish, harvests,
  repairs, upgrades, discoveries through the telescope, paintings, books and royalties) and
  the game's skill challenges: Body Builder, Fitness Nut, Marathon Runner, Super Friendly, Everybody's Best
  Friend, Comedian, Star Chef, World-Class Chef, Menu Maven, Commercial Fisherman, Amateur
  Ichthyologist, Master Farmer, Botanical Boss, Electrician, Plumber, Tinkerer, Celestial
  Explorer, Teacher Extraordinaire, Chess Grand Master, Brushmaster, Proficient Painter, Master Painter, Prolific
  Writer, Speed Writer and Specialist Writer, with the scripts' own thresholds (200 hours,
  150 fish, 50 repairs…) and the game's texts. Earning one brings the game's notice and,
  where there's something to change, its reward: Fitness Nuts aren't tired by cardio nor Body
  Builders by the gym, Super Friendly Sims' friendships never fade, Comedians' jokes land,
  Electricians are never shocked, Plumbers' repairs never break again, and Master Painters'
  paintings are worth double. Kept in saves.
- **Lifetime wishes**, the base game's own (CEO of a Mega-Corporation, Leader of the Free
  World, Become a Master Thief, Rock Star, Swimming in Cash, Super Popular, Heartbreaker,
  Master of the Arts, Renaissance Sim, Professional Author, The Culinary Librarian, The
  Perfect Garden, The Perfect Aquarium, Gold Digger, Chess Legend, Surrounded by Family, Jack
  of All Trades and more; all 32 of them), with their icons, targets and rewards
  from the game's dream tables. Create-a-Sim offers five that suit the Sim's traits; a child
  growing into a teen picks one in the game's dialog; Sims moving in without one take the
  best fit (one not already half done). The wish sits beside the others with its progress
  (§12,000 of §50,000, Painting 7/10 · Guitar 4/10, level 6 of 10), and fulfilling it is worth
  20,000 to 35,000 lifetime happiness. Kept in saves. A townie marrying in brings their share
  of their family's funds (marry a Landgraab, an Alto or a Goth to start on Gold Digger).
- **Lifetime rewards**: the game's reward traits, bought with lifetime happiness at their
  original costs. High mood also earns passive lifetime happiness at the original rate,
  with fractional progress retained across saves. Its dialog shows each reward's icon,
  name and description: Steel Bladder (bladder stays full), Dirt
  Defiant and Hardly Hungry (hygiene and hunger decay at one quarter speed), Fast Learner
  (+15% learning, including gardening, repairs/upgrades, career study and rabbit-hole lessons),
  Fast Metabolism (+25% body-shape change), Professional Slacker, No Bills Ever (new household bills stop while a
  reward owner belongs to the household), Opportunistic (bigger
  opportunity rewards), Attractive, Extra Creative (paintings and books earn more), Super
  Green Thumb (1.15× plant quality at planting, retained in saves), Discount Diner,
  Complimentary Entertainment, Bookshop Bargainer (25% book discount), Haggler (15% shop
  discount, additive with Bookshop Bargainer), Speedy
  Cleaner (3× cleaning rate), Multi-Tasker (+3 work performance, 1.5× homework rate),
  High Roller (1.33333× royalties), Vacationer (20% of the normal missed-work penalty),
  Legendary Host (every party a hit), Long Distance Friend (friendships never drift), Fertility
  Treatment (a baby likelier), a new lifetime wish, and a Mid-Life Crisis (all their traits
  chosen again, by the game's trait pictures; Escape thinks better of it, and the lifetime
  happiness comes back); and the reward objects, which go into the Sim's inventory to place on the
  lot: the Food Replicator (a plate of something at the push of a button, eaten at the table),
  the Body Sculptor (an hour inside to come out fitter, slimmer or fuller) and the Moodlet
  Manager (set a mood: flirty, inspired, pumped, having fun, well rested), the Teleporter
  (*Teleport To ›* any lot there is to visit: there at once, no drive), and the Collection
  Helper (gold gem tags in Map View on the gems, metals and space rocks lying about the lot
  being visited, a click to collect one, and where they turn up on other lots, a click to go).
- **Opportunities** from the game's own tables: by day, Sims are offered ones that suit their
  career or skills in the game's dialog (its icon, name, description and reward); taken-on
  opportunities are listed in the Opportunities panel (O) with their deadlines and are done
  at the right venue during its hours (Business Sims sign deals at the office, cooks compete
  at the restaurant...), paying money, performance at work or skill, with the game's
  completion and failure texts. A career's boss may instead hand over a book to read (the
  game's `kReadBook` ones, a hundred of them: "Grey Matters" for a neurosurgeon, "How to Run
  Recess" for a playground monitor): it's on the household's shelf, and once it's been read to
  the end, the next day at work it's reported on, for performance and the boss's liking. Others
  are a venue's task done first and then reported on at work (a reporter checking out a lead
  at City Hall, a doctor at the school's blood drive), some only on a day off, at the weekend or
  on weekdays, as the game's; or things to take in to work, taken from the inventory at the
  shift's start, the cheapest first (a painting worth §750 for the business office, three Nice
  apples for the hospital, five sharks for the restaurant). And some are done with a Sim of the
  town, picked as the game's `TargetData` asks (an acquaintance, a stranger, a co-worker not yet
  a friend, someone in a career) and named in the texts: becoming their friend, best friend or
  enemy (then reported on at work, for a career's), or the game's *Deliver Opportunity* social
  with them, offered under the opportunity's own words ("Convince That Technology Is Cool",
  "Deliver Painting") once what it asks is held (produce of a quality, a painting of a size), the
  things handed over. A stranger asked for drops by the lot a few hours on, to be found.
  `OFFER=book|venue|bring|deliver|friend` (tests). Kept in saves.
- **Map View**: zoomed out over town, every lot gets the game's map tag — the household's
  home in green with a star, other homes and empty lots, and each venue's own glyph (cut from
  the game's map-tag atlas); hover for the name, click a venue for its activities or a home to
  fly there. The household's Sims have tags of their own, their faces where they are (at home,
  out on a lot, in a venue, at work; clicked, that Sim's selected), and the selected Sim's
  opportunities theirs, in the opportunity's icon, at the venue where each is done or by the Sim
  it's done with, what's to be done on hover; tags that would cover others moved along beside
  them.
- **Parties**: *Throw Party...* on the phone puts up the game's party planner during the call.
  It offers the kind of party (a house party; a wedding, with one of the household engaged; a
  birthday party; a funeral, with someone buried on the lot), the dress code (casual, formal,
  swimwear) and the start time, typed in, AM or PM. Everyone the household knows is listed,
  filtered to all, friends or co-workers, each with their picture and liking, and up to ten are
  moved to the guest list with the arrows or a double click. Accept stays greyed, its tooltip
  in the game's words, until the party is possible: 9 AM to 9 PM, at least an hour's notice.
  Friends and romances always come; others come by how well they're liked, now and then
  bringing a friend. Guests arrive in the dress code and mingle. They stay two to four hours,
  longer the better they get on with the household and the better their mood; the tired and the
  miserable go home, and children at ten. Each guest's mood as they leave counts towards the
  party and moves their liking for the host. When the last one leaves, the party is judged by
  the game's thresholds: an average mood over 65 is a great party (Threw a Great Party), under
  10 a lame one, with the game's own messages. A birthday party where nobody has a birthday,
  or a wedding where nobody marries, fails. At a wedding the couple has Wedding Day, the
  guests stop to watch the vows, then clap, cry, beam or throw rice (the game's wedding
  clips), and a couple who don't marry miss their wedding.
- **Mail**: on Mondays and Thursdays the mail carrier walks up in uniform, puts the bills in
  the mailbox and the flag up (the game's animation); they're paid there (Sims see
  to them on their own too); bills left three days bring the repo man, who takes things worth
  what's owed. A Good Sim can donate at the mailbox (an Evil one to undermine the cause), once
  a day: §100, §250 or §1000 to either of the week's two causes from the game's `Charity` table
  (its general ones and their traits', in the game's names), for Charitable (Fiendishly
  Delighted) 10, 15 or 30. The paper is delivered every morning, to read or look for a job in. Bills are
  the game's 4.5% of what the home lot's things are worth, and things lose worth as the game
  has them do: 15% once the shopping's done (till then they sell back at full price), 10% of
  their price each midnight after, never more than 40%; burnt things are worth nothing. Sold,
  stored in the family inventory or billed, they go at what they're worth now.
- **Death**: an elder whose time has come collapses and the Grim Reaper appears in his robe
  with his scythe (the game's own Reaper animations), raises a tombstone where they fell and
  vanishes; the family is heartbroken and can mourn at the tombstone. Sims can also die of
  hunger (a day and a half starving, with a warning halfway) and of electrocution: fixing a
  TV, computer or stereo with little Handiness can shock them (the game's Singed moodlet and
  shock animation, the repair failed), and a second shock while still singed stops their
  heart. A swimmer whose pool's ladders are taken away can't get out: they swim on, tiring,
  and drown (the game's drowning animation; the tombstone at the pool's side). Each death has
  the game's own last moments, and its ghost its own colour. A tombstone's "Engrave Epitaph"
  puts up the game's box to type the words in (its own offered to start: "Here lies Parker
  Ghostly, always loved."), and "Read Epitaph" shows them; kept in saves.
- **Meals**: cooking serves eight portions, matching the installed game's group-meal tuning,
  and platters switch to the recipe's original half-depleted model at four servings when available,
  while seated meals use their half-eaten plate model at the original seven-bites-remaining threshold,
  with meals' source objects, recipes, remaining servings and positions retained in saves
  (including delivered pizza and cut birthday cakes),
  with trait-aware post-meal cleanup that preserves queued player commands. Favorite-food
  satisfaction applies to both seated and standing meals. Menus follow the original hours:
  breakfast from 1am, lunch from 11am, dinner from 5pm and weekend brunch from 9am–3pm.
  The meal goes on the game's serving platter on the nearest counter, and the cook calls the household to it (the
  game's wave over): whoever's hungry and not busy with something they were told to do comes
  for a plate (one at a time at the platter, in the order they get there: the cook, beside
  it, first). Sims grab a plate and sit down at a dining table or counter stool to eat (the
  game's sit-down and bar-stool eating animations, plate on the table, fork in hand), or eat
  standing when every seat is taken, and leave dirty dishes that neat Sims clear away. Guests
  eat but don't cook, children don't use the stove. Or phone for a pizza: within the hour the
  delivery, in the game's pizza uniform, carries the pizza box in to the kitchen counter.
  What's left of a meal goes in the fridge once it's been out a while (neat Sims see to it
  first, slobs never), to be had another time ("Eat Leftovers...", each dish in the fridge once,
  as the game lists them: a plate of it at the table);
  the fridge keeps a dozen servings, and they're kept in saves. Leftovers go off, as the
  game's: ten hours times the fridge's tuned multiplier (the cheap fridge 70 hours, the
  moderate 120, the expensive 210; the reward fridge's never), listed "(Spoiled)" then; the
  fridge's *Clean Out* (teens and up, the Neat keen to) throws them out, the bag carried out
  to the trash. The fridge's "Have Quick
  Meal ›" is the game's snacks (Cereal, Bread and Jam, Canned Soup, Ice Cream, Juice), taken
  out and carried to the table; a Microwave Meal (not for children) is put in the microwave
  (its door swinging open), checked on while it heats, taken out and carried to the table the
  same way. A group meal is served a plate at a time: the rest wait their turn.
- **Recipes** from the game's recipe list: the fridge (and the stove) offer the game's food
  menus, "Have Breakfast/Lunch/Dinner ›" (made for one: the cook's own plate), "Serve
  Breakfast/Lunch/Dinner ›" (a platter for everyone) and "Serve Dessert ›", each recipe with
  what its ingredients cost, cooked at the stove nearest the fridge, with the recipes the Sim
  knows for that time of day (Mac and Cheese and
  Waffles to start; Goopy Carbonara, Spaghetti, Key Lime Pie, Lobster Thermidor... as Cooking
  grows; meatless ones for vegetarians), the rest from recipe books bought at the bookstore's
  shop at the game's prices. The food is the game's own models in their geometry states (those named
  only by their rig, Waffles, Autumn Salad, Sushi, found through it) — the dish
  on the serving platter, a plateful in front of each Sim — scraped clean once eaten. The
  Culinary Librarian lifetime wish asks for every one. Learned recipes are kept in saves.
- **Ingredients**, as the game's: a recipe's (up to three, of a kind or any of a kind of thing:
  a Tomato, any Fish, any Ingredient for Stu Surprise) come from the cook's inventory, then the
  fridge, and what's missing is bought there and then at its price and half again (the menus
  show what that comes to: Spaghetti §5 from an empty fridge, nothing with a tomato in hand); a
  recipe needing what can't be bought (a Lifefruit) isn't offered. What it's made of counts
  towards how it comes out: a perfect tomato's thirty of the game's food points, a horrifying
  one fifty against. A household's fridge starts with three each of what the simplest recipes
  take (cheese, lettuce, eggs, hot dogs, tofu), and produce and fish can be put in it from the
  inventory ("Put in Fridge"); it's kept in saves.
- **The grocery's shop**, the game's own dialog: "Shop" there (the plaza's grocery too, found by
  its rabbit hole) and it's up when the Sim goes in, the game paused: what the grocery sells by
  tab (produce, meat, fish) at its prices (produce at half again, being Nice), "Shop by Recipe"
  (the recipes the Sim knows, a recipe's ingredients together) and "Sell" (their produce and
  fish at a tenth over their worth); rows added to the cart, the cart's lines with their counts
  and cost, the total and the funds, and "Buy Items" puts what's bought in the Sim's inventory.
  `SHOP=1` puts it up for the selected Sim (a test). The grocery's menu also has the game's quick
  sales for what the Sim carries, with what it'll fetch: "Sell All Fish in Inventory (§…)" and
  "Sell Fruits & Vegetables (§…)" (`Grocery.SellFish`, `SellFruitsAndVegetables`): in for a
  moment and all of it sold at the shop's price (`QUICK_SELL=1` with `GIVE`, tests).
- **Plumbob**: over the Sim's head wherever their animation has it (lying in the bath, sat
  down, a child's lower).
- **Props in hand**: the game's own plates, forks, books and guitars, held as its animation
  clips place them (each Sim clip's companion prop clips, and their parent events moving a
  prop from slot to slot: the SimLife Goggles go from the hand onto the face).
- **Endings**: interactions end the way the game's do before the Sim moves on: getting out of
  bed (the cover thrown back), stepping out of the shower, closing the book, folding the paper,
  the last of the washing-up, the knife set down; Sims sit down into chairs, sofas and bar
  stools and get up out of them with the game's animations.
- **Objects that move**: objects with moving parts are skinned to their own rigs, and play
  their half of the Sim's animation in step with it: the fridge door swings open, food comes
  out, and the door shuts again; shower doors, dresser drawers, swings and the rest likewise.
  Left alone, they come back to rest.
- **Games**: the Maxoid Game Simulator, sitting on the floor with the game's controller in hand
  (children too), and the SimLife Goggles, put on to explore virtual worlds (action, fantasy
  and space adventures, teens and up), with the game's animations; both are great fun. Teddy
  bears and the little toys (a boat, a rocket, a pony, a robot, a dragon...) are played with by
  children (sitting with the toy in their hands) and toddlers (hugging it), with the game's
  clips for each.
- **Thought and speech balloons**: the game's own balloon art and balloon table. Sims think about
  needs running low, new moodlets and their traits, dream while asleep, and take turns showing
  what they're talking about (small talk about the weather, their work or interests; insults,
  compliments and flirts with the game's like and dislike marks).
- **Socials** by the game's categories (Friendly, Funny, Romantic, Mean, Special) with its own
  animations: chatting, jokes, funny and dramatic stories, bragging, goofing around, silly
  faces, crying on a shoulder, cheering up and apologising; flirting, embracing, gazing into
  eyes, back rubs, leaping into arms and kisses up to the dip kiss as romance grows; insults,
  yelling, irritating, slaps, declaring a nemesis and fights (the grapple and headlock, won
  by the athletic and the brave, the loser embarrassed) for those who don't get on. On the
  phone (the game's cell phone in hand, with its dialling and chatting animations) Sims chat
  with friends who aren't about — half an hour's talk, good for Social and the friendship on
  both sides (lonely Sims at home alone call a friend by themselves) — or invite them over
  (they come up to the front door and ring the bell, the game's ring, and wait there until
  someone of the household goes to greet them and let them in; left two hours, they go home),
  prank call them (the game's `CallPrank`: the Childish, the Friendly and Loners laugh along;
  anyone else is put out, the talk between them turned Insulting, and the prankster has a
  Successful Prank), order pizza and call the services, or take time off work (the game's
  `CallToTakeUnpaidTimeOff`): within four hours of a shift, *Call In Sick* (when sick, a paid
  day off) or *Call In Fake Sick* (the same, but found out at the day's end 10% of the time,
  more for the absent-minded, losers, the unlucky, anyone who went out and those who call in sick
  often, less for Workaholics and the lucky: 25 performance off); or *Take Unpaid Time Off...*
  a day, two or five, not again for 48, 72 or 240 hours; or quit. In an emergency they *Call
  Police* (a burglar about) or *Call Firefighters* (a fire at home), when nobody has yet, and
  *Call Everybody Home* brings the household home from other lots. They *Invite Out* someone
  they know to a community lot, or *Ask Out on Date* someone romantic with them (both teens, or
  both grown: the game's `CallInviteToLot` and `CanGoOnDate`), picking the place; they head
  there, and whoever was asked turns up soon after they arrive (on a date, the date begins), or
  gives up waiting after six hours. Calls come in too, as the game's (unless
  the phones are silenced, the game's *Silence Phone*): every six hours or so,
  from seven in the morning to ten at night, someone the household knows may ring (for a chat,
  liking them 25 or more; to hang out, 40 or more). The phone rings (with that Sim's ringtone:
  *Phone Settings... › Change Ringtone... ›* offers the game's others, Old Standard, Staccato
  Beeps, Ecclectic Electric, My First Ringtone, Piccolo Pipes and Red Alert, from its
  `Ringtones` table, a ring of the new one heard as it's chosen, kept in saves), it's answered with the
  game's clip, and the game's question comes up: "Bella would like to chat. Does Mia want to
  talk?" (Sure: a chat on the phone), or "Do you want to hang out?" (I'll Come Over: off to
  the caller's home in town; At My Place, when they've none: they come over). Left ringing
  25 minutes, it's a missed call. `CALL=chat` or `CALL=invite` rings at once (a test).
- **Conversations** go as the game's: each pair talking is in a short-term context, a
  commodity and how far it's gone (OK, Friendly, Very Friendly; Amusing, Funny, Hilarious;
  Flirty, Seductive, Hot; Dull, Odd, Impolite, Awkward, Steamed...). How a social comes across
  is decided by the game's own rules, the social's and its 478 general ones for what it's meant
  as, the most specific that fits first: by the context, liking, the target's mood, either
  side's traits and Charisma (Charisma 3, 6 and 9 win over those who'd otherwise be cool),
  partners elsewhere, repetition (the same social once too often, Chat's four times, falls
  flat), the holidays. A good social taken neutrally, or a flirt taken awkwardly, is rejected.
  The outcome pushes the context its way (a neutral reply halves a good one), and liking moves
  by the context's own step: +2.5 to +3.3 a social while they dislike each other, +1.67 till
  they're friends (40, about two dozen socials from strangers), less after; the witty gain more
  from jokes, the charming from anything; boring, creepy and rude contexts cost the most
  between good friends. Relationships are the game's: Friends at 40, Good Friends at 60, Best
  at 80, Disliked from -20, Enemies only sworn ones; romance is the game's flag, a first kiss or
  a confessed attraction making them Romantic Interests ("Let's Just Be Friends" undoing it),
  its socials offered as the conversation warms rather than by a meter: four flirts taken well
  make it Seductive (a kiss on the menu between friends), more make it Hot (going steady between
  romantic interests, a proposal between partners, WooHoo). A social taken well earns Charisma
  once a Sim has the skill, by the context (100 points in an OK one, up to 200 in a very friendly
  or hilarious one). Each midnight liking drifts by the
  context's own rate (two a day in a good one; a grudge softens by three, or one while it's
  still sour) and the context cools; romance cools after three days apart unless they're
  together. The socials offered are the game's menus for the context and the relationship
  (its `SocializingActionAvailability`): each submenu's from its commodity's context, the
  conversation's own if it's in it, else its first (OK, Amusing, Flirty, Impolite), for the
  pair's state or the rest: a kiss once things are flirty between romantic interests or
  partners, or seductive between friends; a joke once the conversation's funny, silly faces and
  funny stories before. Of their own accord Sims pick among the socials offered them by the tone
  they're after, as the game's `CommodityTable` weighs each social's against it: the one their
  traits favour (the flirty romance, the mean-spirited insults, the witty jokes, the humourless
  dull talk), their relationship's (friends friendly, sweethearts amorous or friendly, foes
  insulting), romance once things are seductive; none in a tone their traits keep them from (the
  Good and the Friendly never insult anyone of their own accord).
- **WooHoo**: WooHoo and Try for Baby, accepted, take the couple to the nearest free double
  bed (the game's `FindNearestBed`): into bed on either side, the game's WooHoo under the covers
  (its two parts, the bed's covers rolling with it), and out again, closer for it.
- **Families grow**: couples can try for a baby; the pregnancy goes by the game's hours:
  morning sickness from hour 8 (and now and then till the bump shows at 24), the pregnant
  waddle from 32 (and no running), and at 70 the waters break (puddles), Baby is Coming, and
  contractions every few minutes (the game's animations), "Go to the Hospital" on her own
  menu while it lasts. At 72 the baby comes, at home (the game's home-birth animation) or at
  the hospital, where she's in a little better spirits; twins one time in twenty, triplets
  one in a hundred (three and a half times as likely with a Fertility Treatment, and once more
  as likely for each hour of KidZ Zone on TV or the children's radio station in hearing while
  pregnant, as the game's `mMultipleBabiesMultiplier`), room allowing; a girl or a boy at
  evens, swayed a twentieth for each watermelon eaten (a girl) or apple (a boy), at most three
  twentieths, as the game's `IncreaseFemaleChance`. Each baby's traits come of her mood over the
  pregnancy (the game's `GetAverageMoodForBirth`: five more for each of the two pregnancy books,
  "Totally Preggers" and "Baby Incoming", that either parent has read through, and five more for
  the doctor's advice, the hospital's *Get Medical Advice (§200)*, three quarters of an hour,
  offered only while pregnant and to those who can pay), as the game's do: an
  unhappy one gives bad ones, an ordinary one two inherited (from the parents half the time),
  a happy one one, a very happy one none, the rest the player's to choose in the traits
  picker; each is named in the game's box (its words saying what the baby was born with),
  It's a Boy, a Girl, Twins or Triplets for both parents, and a crib for each (the game's
  swaddled baby model). Grown-ups feed, change, cuddle and settle babies (cradled in
  their arms) and pick up, read to and put toddlers to bed; toddlers crawl about until a
  grown-up has taught them to walk (three lessons, with the game's kneel-and-hold-hands
  animation; talking is taught the same way, and both show on the toddler's Skills tab), play
  with toy boxes, xylophones and peg boxes, nap in cribs and cry when neglected. A child plays
  *Play Peek-A-Boo* with a toddler stood on the floor (the game's `PlayPeekAboo`: children only,
  under Care, not with one in arms or the crib or busy), hands over the face and away with the
  game's `c2p_soc_playPeekAboo` clips on both sides, a quarter of an hour of company for both
  (its Social 100 an hour), and of their own accord when either's lonely.
- **The activity table**, as the game's (`ActivityTable`): four places round it, toddlers and
  children each at their own ("Play with Blocks"). A toddler shakes and chews a block (the
  pack's `p2o_toyBlocks` clips, the block in hand). A child kneels, gathers the blocks out
  before them and builds, the loops low, middling and high as it goes up: the blocks
  object's own geometry states, a pile, then half built after seven loops
  (`kBuildLoopsToNextStage`), then whole, a house at first and, as their hidden Blocks skill
  grows, a castle, a sphinx, a bridge or a tower (`kBuildingsAtSkill0` to `4`); proud of it,
  they knock it down themselves after a while and start the next. Another child can "Knock
  Down" a structure (greyed with the game's "Wait for them to build something before knocking
  it down!" while there's only a pile): from the spot beside it (the game's mirrored one on
  the builder's right), the two playing the pack's knock-down and reaction together, the blocks
  scattered as the clip has it; fun for the one, the builder less fond of them. Done, they
  clear the blocks away and get up. `BLOCKS_TEST=1`, `BLOCKS_KNOCK=<s>`, `BLOCKS_DIST` (tests).
- **Curfews**, as the game's: children are home by ten at night and teens by eleven (till six),
  with a word an hour before for anyone still out. A child out after it without a grown-up of
  the household near goes home; a teen out unsupervised is Out After Curfew (not a Good one),
  and from half past eleven may be caught by the police every half hour (less often if
  Rebellious): brought home, and Caught After Curfew.
- **Door locks**, as the game's `LockDoor`: a door of the household's home can be locked from
  its menu ("Lock..." for Everybody, Everyone but Myself, Everyone but My Household, or all
  but the Sims picked under "Specify Sims for this Door"), and unlocked; whoever it's locked
  against can't get through ("can't find a way to get there"), their ways planned with that
  doorway shut. Locks are saved with the door. Doors are drawn in the game's `unlocked`
  state (no tomb chain and padlock), in the lot's own designs. `DOOR_LOCK=Everybody` locks
  every door of the home (a test).
- **Potty training**, as the game's potty chair: a grown-up of the family can "Potty Train"
  a toddler there (from the chair's menu): the toddler sits on it a quarter of an hour (the
  game's sitting animations) with the grown-up encouraging them, if they're in a good enough
  mood; three sessions train them (a Family-Oriented teacher's count half as much again), and
  it shows on their Skills tab. Only trained toddlers use the potty by themselves (diapers till
  then). Each use leaves it to be emptied ("Empty", a chore for the household), and it
  overflows into a puddle past two. `POTTY=1` has the selected Sim train the household's
  toddler (a test).
- **The high chair**, as the game's: a grown-up of the family can "Put Lucy in High Chair"
  (the toddler comes over and is lifted in with the game's clips), "Give Baby Food" once
  they're sat there (eaten in the chair over the game's half hour, hunger filled to the full;
  a toddler who isn't hungry tosses it), and "Take Out" again. Left sitting, a hungry toddler
  fusses in the chair with its own crying clips.
- **Town families**: every world's premade households (the Goths, Landgraabs, Altos, …) with
  their names, bios, family portraits, traits, careers, skills, marriages and homes — play one
  of them, or meet them around town.
- **Play**: choose a furnished house (with the game's lot pictures) or an empty lot (moved
  onto with a starter home of furniture on a wooden deck: real floor in the catalogue's
  Rustic Wooden Planks, over the highest ground under it on a foundation down the slope, to
  build on, paint a plank at a time or wall in as rooms), buy
  mode with the game's own catalogue pictures (base game and every installed pack's) and
  every catalogue object on its tab by the game's own grouping (smoke and burglar alarms,
  gnomes, sprinklers, picnic tables and trees under Electronics, Outdoors and Misc), each in
  any of the game's designs for it (the catalogue's colour and pattern presets, drawn from
  their texture recipes: the country couch in blue dots, green stripes, red plaid, cowhide or
  roses; picked from swatches while it's in hand, and kept in saves) or, in Create a Style,
  any colour of the palette on each of its colour channels (solid colours, and fabric, wood
  and the like shifted to the colour as the game's colour wheel does, keeping the grain;
  rendered afresh from the installed game in the background); the eyedropper takes up a new
  one of any object clicked in its design (the town's own furniture too), or the covering of
  a wall side or floor to paint with; paintings, mirrors and
  wall lamps hang on the wall under the pointer, and go with it when it's cut away; the
  town's houses are furnished in the very designs their builders chose (each placed object's own, drawn from
  the lot data: quilts, cribs, counter tops and upholstery as they were),
  multi-storey navigation by stairs, walls up, cut away or down (the HUD's walls button or
  Home), Sims walking round walls and fences however they lie on the grid (through doorways,
  arches and gates, under curtains, over a house's floors out over a hillside), day/night with
  lamps and street lights. Sims deciding on
  something by themselves think of it in a balloon with its picture.
- **Build mode painting**: the catalogue's wallpapers and floor coverings (every base-game
  pattern with its name and price, swatched from its texture recipe) on Wallpaper and Floors
  tabs; click a wall side or one floor tile, or Shift-click to cover its room. Room fills follow
  current wall boundaries, including diagonal partitions, and leave the other side untouched.
  Identical coverings are skipped; prices reflect only the changed surface area. Each comes in
  the game's colour presets for it (swatches under the patterns) and, in Create a Style, with
  any colour of the palette on each of its colour channels (solid colours, tinted patterns,
  and woods and fabrics shifted to the colour keeping their grain). Repainting is charged,
  sounds like the game's build tools, and is kept in saves. Clicking bare ground with a floor
  pattern lays paving that follows the current terrain, including sculpted slopes; undo restores
  the previous ground and funds, and saved paving retains its corner heights.
  Shift-click or the room-fill button also lays paving throughout a bare enclosed room,
  respecting diagonal walls and pools. Outside an enclosure it still affects only one tile.
  Hover outlines show the wall sides or floor triangles that will change, following paving
  slopes; green means affordable and red means insufficient funds. Previewing changes neither
  the lot nor its funds/save history.
  A cursor-side price quote shows the exact charge before clicking, or “No change · §0” for
  identical coverings; unaffordable quotes are red and cannot alter the lot.
  Hover targeting is cached per surface and refreshed after geometry, terrain, texture or
  fill-mode changes, avoiding repeated room searches while the pointer stays on a surface.
  The covering eyedropper samples the exact triangle of diagonal flooring, supports outdoor
  paving, and chooses the nearer covered floor or wall instead of always preferring a wall.
  Newly rendered custom coverings keep a style recipe beside their cached texture. Sampling
  them restores the source pattern's price, preset and editable colours, including after reload.
  Custom furniture textures likewise retain their preset and colour recipe when picked up,
  sampled with the eyedropper or retrieved from inventory, so further edits start from that design.
  Wallpaper picking and outlines follow each wall's authored foundation/split-level elevation.
  Wall-mounted objects also snap at that elevation; multi-tile objects cannot bridge wall
  sections with different base heights.
  Floor picking uses the nearest occupied tile elevation, including raised/split-level tiles;
  holes expose lower visible floors instead of selecting an empty storey plane.
  Upstairs furniture requires support at its placement height across the entire footprint,
  including interior tiles; it cannot bridge holes or lower sections of a split-level floor.
  Existing door/window slots reject overlapping openings in both preview and placement;
  moving an opening ignores its own retained source so it can return to the same slot.
  Doors, windows and wall decorations snap to 45-degree walls as well as axis-aligned walls,
  with diagonal grid-section widths, facing and occupancy checks.
- **Out on the town**: Sims drive to the parks, the library, the gym, the beach and the
  other community lots (from the lot's pie menu or its map tag) and use what's there: chess
  tables, computers, bookshelves, swings, grills, restrooms. Each lot gets its own walk grid
  and floors, upstairs as well (reached by its stairs and elevators: Bridgeport's rooftop
  clubs at the top of their towers, the camera rising with the Sim and the floors above
  them out of the way), its walls come down as the camera moves in, Sims on it keep to it in
  their own choices, townies turn up during the day to use the place too (and to meet), and
  "Go Home" drives them back while the household carries on at home. Bridgeport's
  apartments and storefronts stand inside building shells, taken away like walls and roof
  when the camera comes in close.
- **Visiting the town's families**: a home on the map where one of the town's households
  lives offers *Visit Lot*. Whoever of the family is home is there (grown-ups with a job are
  at work nine to five on weekdays, children and teens at school eight to three), going about
  their own lives in their own house. The visitor goes to the front door and rings; one of them
  comes to greet them in, and if nobody answers they're left outside. From eleven at night the
  hosts ask the visitor to go home. The family met are kept, with what they think of the
  household, like the household's other acquaintances. `HOME_VISIT=1` drives the selected Sim
  to the nearest home with someone in.
- **Skill classes**, as the game's: *Attend Cooking Class (§400)* at the bistro, Athletic at
  the stadium, Gardening and Logic at the science lab, Writing at the business office, Guitar
  at the theatre, Charisma at city hall, Painting at the school, Handiness at the military base,
  Fishing at the grocery, and Riding at the Equestrian Center (two hours for §500, its
  `kClassRidingCost` and `kClassRidingDuration`, teens and up, not while a competition's on
  there). Each is an hour, from eight in the morning to four in the
  afternoon, once per skill, from the lot's menu or its map tag. A class gives the skill's
  first level's worth of points, and one class a day is a fifth off. Taken classes are kept in
  saves. `--do "Class Cooking"` attends one.
- **Skill books**, as the game's (its `BookSkill` table): the bookstore sells the Cooking,
  Gardening, Handiness, Logic and Charisma books, three volumes each ("Handiness Vol. 1: Unplug
  It First!", §50 to §750). Bought, they're on the household's shelves; a bookshelf's *Read a
  Skill Book ›* lists those within the Sim's skill (each volume for its levels) with how far
  they've got. Read in a chair, a page a minute (a Bookworm a quarter more), each page worth
  the book's points in its skill, on until it's finished or a need presses; the place is kept,
  in saves too. `--do "BuyBook Handiness Vol. 1"` and `--do "ReadBook Handiness Vol. 1"` (tests).
- **Books to read**, the game's (its `BookGeneral` table: 184 novels, biographies, poetry,
  children's books...): the bookstore's *Shop for Books* puts up the game's shop dialog, its
  "General" tab the books it sells by genre at their prices, "Skill" the skill books and
  "Recipe" the recipe books the Sim could learn from (a Bookshop Bargainer or Haggler pays
  less); bought, they're on the household's shelves (a recipe's, learned). A bookshelf's *Read
  a Novel ›* lists the household's, with how far the Sim is into each; read in a chair at the
  book's own pages a minute (a Bookworm's faster rate), for fun by the game's sum (a dearer book
  more, each time it's been read before less, twice for a Bookworm), the place kept between
  sittings and in saves. `SHOP=books`, `NOVEL=<title>` and `OFFER=book` (tests).
- **The venues' own menus**, as the game's rabbit holes have them. The theatre has an evening
  show every night from five (§40): a movie most nights, and on Friday to Sunday one night in
  two a play, a symphony or a concert. There's a weekend matinee from noon (§30), each with
  the game's moodlet (Saw Great Play +25, Saw Great Symphony +30...). The stadium has games on
  Sundays and Wednesdays from two (§60, Saw Great Game) and concerts on Friday and Saturday
  evenings. The bistro (eleven to eleven) and the diner (all day and night) serve a meal (§50,
  §75 for dinner, a fifth off before six; the diner §12 and §18) and drinks. Both fill the Sim
  up, the bistro's meal the better. The day spa offers massages, facials, body treatments,
  manicures and spa days, each at three levels with the game's prices, lengths and moodlets
  (Relaxed, Smooth Skin, Rejuvenated, Nice Nails, Completely At Ease); the better ones ease
  away bad moodlets. The grocery buys the produce and fish carried for a tenth over their
  worth. The science lab takes the butterflies and beetles carried (the game's *Donate Insects
  to Science*), paying their worth and thanking the Sim by the rarest of them ("Wow! You've made
  some great discoveries!" for an extraordinarily unusual one), or says where to find some if
  there are none (`DONATE_TEST=1`, tests). City hall, the science lab, the military base, the theatre and the mausoleum can be
  visited: Bored, by age, else Fascinated, Intrigued, Impressed, Educated or excited. The
  mausoleum's catacombs can be explored for gems, seeds and old books, with a one-in-four
  chance of being Horrified. At city hall, from nine to six, a young adult or older can
  *Change Name... ›* (the game's `CityHall.ChangeName`): their own, or a child's of theirs who's
  a teen or younger, as its picker offers; inside, the game's "Official Name Change" box asks
  for the new first name, then the new last (each kept as it was if nothing's typed), and the
  family tree takes the new name (`NAME_TEST=1`, tests). At ten on a Saturday or Sunday
  morning, one time in five, a protest starts outside city hall for two hours (the game's
  `kTimeForProtestCheck`, `kDaysCanProtest`, `kChanceOfProtest`, `kProtestDuration`): up to
  three of the town's Sims walk up to its gathering spot (the rabbit hole's own slot, from there
  up to six metres out in a 45° cone) and protest facing it with the game's `CityHallProtest`
  clips, the sign pulled out, raised, waved and put away again, all the signs one of the game's
  fifteen pictures (no astronauts, no yetis, radioactive...). Passers-by stop to see it and
  react as their traits take it (`ReactToProtest`: a sigh from the Good, a boo from the Grumpy,
  Hot-Headed, Mean-Spirited or humourless, the Snob's head turned, the Evil and Party Animals
  delighted... else a cheer or a boo). While it's on, city hall's menu has "Join Protest": the
  Sim drives over and protests with them till it's over (fun, the game's `Fun=10`), then comes
  home (`PROTEST=1|join`, `PROTEST_CAM=1`, tests). Meals, drinks, shows, games and visits can be gone to with someone,
  as the game's "Eat Here With...": a *With ›* menu lists the household and any visitors about;
  both go, and they come back liking each other more (the game's 5 to 15). `--do "VenueWith
  bistro:Eat Here"` takes another of the household along.
- **Sim panel tabs**, as the game's: Needs; Skills (each skill learned with its icon, level
  and progress to the next); Career (the job and level, hours, days and pay, the performance
  meter and the next promotion, and how they go about their work: normally, working hard
  (3 performance an hour more, 10 fun less), taking it easy (1.5 less, 20 fun more), hanging
  with co-workers, sucking up to the boss (where there is one), or studying the career's
  skill on the job; elders can phone to retire, on a
  pension of half their average day's pay, paid each morning); Simology (the lifetime wish and how far along it is, traits
  with what they mean, lifetime happiness and the rewards bought). F5 to F8 switch tabs.
- **Fences and railings**: every lot's fences (picket, rail, iron, garden edging) and its porch
  and balcony railings, from the lot's fence posts and the catalogue's fence pieces (straight
  and diagonal runs, posts); Sims can't walk through them.
- **Pools**: the lots' pools (Le Petit Shark Pool Center, the apartments', the gym's, estates')
  are let into the ground with their tiled floors and sides, a stone coping and clear turquoise
  water over the mosaics; the terrain is left open over them. Sims swim from the ladders: they
  change into swimwear (the game's own: trunks and a bare chest, swimsuits and two-pieces),
  climb down, swim about the pool with the game's swim cycle (building Athletic skill) and
  climb out, staying in their swimwear until there's something else to do (the hot tub's the
  same). From a diving board they walk out and dive in (the game's
  dives, cannonball included), then swim. At bedtime they change into their sleepwear (pyjamas,
  nightgowns, boxers), and into athletic wear to work out, and dress again after. They undress
  for a shower or a bath (the game's naked outfit, which has no anatomy) under its censor, a
  mosaic in their skin's colours over a man's hips or a woman's chest and hips, and dress again
  after (in pyjamas when it's late, as the game's `GettingOutOfBath`). Every change is the
  game's spin (`a_clothesChange`, a child's own), in a swirl of sparkles with its whoosh, the
  new clothes on mid-turn: by the bed, the shower or the bench before getting in or on (not on
  the way, and not to clean the shower), out of the bath once they're out, at the dresser, on
  the way out to work or into the cold (a walk waits for it, though never on the stairs or in
  a lift). Babies and toddlers are changed as they are. A Sim stopped part way up the stairs
  or in a lift by something else coming up is set down on the nearest floor.
- **Baths**: as the game's: stood in the tub, the taps turned on and the water rising (the
  tub's own water, raised by its half of the clip), sat down, arms and legs washed, then lying
  back; sat up and out at the end. The rubber ducky's played with in the water too, and a
  bubble bath is a tub of foam. A shower over a tub (the Shower of Power) is showered in,
  over its side and back with the game's shower-tub clips, or bathed in.
- **Slippy slides** (Generations'): "Slide" runs at it from its foot and down it with one of the
  game's three runs, carried its length by the clip, or (one time in five: `kChanceFail`) a fall,
  and Slipped! after; fun (75 an hour), and back round for another while it's fun.
- **Playgrounds**: children climb a slide's ladder, sit at the top and slide down, and climb a
  jungle gym's tower, play in its lookout and come down its pole: the game's clips carrying them
  along (its `world_offset` channel, the travel the engine moves Sims by), left where they end
  up. Teens *Hang Out On* them instead (the game's `HangOutOn`, teens only: Fun 30 an hour till
  they've had their fill), up the ladder with the game's `t2o_` clips, idling at the top and
  down again (the slide's own idles, the tower's breather). The dollhouse is played at its open side (by children, and by Childish grown-ups with
  their own clips), and smashed in a temper (the game's `Smash`: only in a strongly bad mood,
  by free will only for the Evil, Grumpy, Inappropriate and Hot-Headed; eight minutes of
  kicking it in, a child's eighteen, with the game's clips), left in its own smashed state (the model's
  `dollhouseSmashed` geometry, baked alongside) till it's thrown away. Kept in saves.
  Spring riders (Generations' `PlaygroundRide`s: the Bust R Bronco, the Rockin' Rocket, the High
  Seas Hijinks pirate ship, the Snappin' Seahorse, the Busy Bee Bouncing Bobble, the future's
  Springy Speeder and BoingBike) are ridden by children ("Ride": Fun 100 an hour, a quarter to
  half an hour, `kTimeRangeForRiding`): up onto it from its side, rocking on its springs with the
  ride rocking under them (its own half of the game's `playgroundRide` clips) and off, playing its
  tune while it's ridden (`GetMusicLoopName`: the rocket's, the pirate ship's...; the bronco has
  none in the game's sounds). A teen or grown-up sets a toddler of the household on one ("Let
  Dakota Ride", picked up first if they're not in their arms; "Let Toddler Ride... ›" for one of
  several, `LetCarriedSimRide`): from beside it, the toddler set on and rocked a while, then taken
  back into their arms, sometimes unhappy at it (`kChanceForToddlerSadReaction`, 0.4); fun and
  company for both. `SPRING_RIDER_TEST=<instance>`, with `SPRING_RIDER_TODDLER=1` (tests).
  The See-Me See-You Seesaw (Generations' `Seesaw`) is played on by children and up ("Play On";
  a Daredevil's "Play On Extreme"), from its places as the game's routing slots have them (a
  grown-up from either end, a child from the ends or beside either seat, `mAdultSlots`): with
  the game's `Seesaw` clips, onto the raised seat and pulling it down, or onto the low one; a
  Daredevil, half the time the north end's up (`kPercentageGetOnAsDaredevil`), runs up the plank
  from the low end to the high seat. Each clip is played from its own place on the seesaw (its
  `world_offset` that place seen from the Sim), the plank playing its half in step. Alone, they sit
  waiting for someone ("Teeter", `WaitToTeeter`: Fun 50 an hour); "Seesaw With... ›" a Sim about
  (within 30 m, `kMaxDistanceToAsk`; greyed with nobody, "There are no other Sims on this lot to
  play with.") has them call them over (`CallOver`, in their voice), who comes to join; anyone
  "Join"s one waiting. The joiner gets on the raised end, the two come level (`Two People
  Idling`), start, and teeter up and down in turn (`Teeter`: Fun 50, Social 70 an hour, liking
  each other the more as they chat, `TryGroupTalk`) till one's had their fun, needs something or
  is told otherwise; then they stop and both get off together (`Exit Two People`, the seesaw left
  north end up), while one alone gets off their end and leaves it down there (`NorthSideIsUp`).
  Told to stop midway, they finish getting off first. Children and teens short of fun go and sit
  on one of their own accord (giving up after `kTimeToSpendOnThisObject` with nobody coming),
  and a child, a Childish Sim or anyone bored nearby joins one waiting. `SEESAW_TEST=1` with
  `SEESAW_WHO`, `SEESAW_NEAR`, `SEESAW_WITH`, `SEESAW_JOIN`, `SEESAW_DAREDEVIL=1`,
  `SEESAW_MINUTES`, `SEESAW_PIE=empty|join` (tests).
  At any of a lot's playground things a child may "Play on Playground" (`PlayOnPlayGround`,
  offered where there's another free on the lot to go on to, `HaveEnoughPlaygroundObjects`): they
  play on the first as its own play has them, and once they've spent the game's time on it
  (`GetTimeToSpendOnThisObject`, the XML's: a spring rider and the lookout tower a quarter hour,
  the slide, swings, seesaw and sandbox twenty minutes) they go on to another
  (`TryMovingToAnotherObject`): first one where someone's waiting for a playmate (a seesaw with
  one sat alone, `PlaygroundObjectNeedsPlayers`), then something of another kind, then another of
  the same, picked at random among those nobody else is on or headed for; with nothing else free
  they stay. A go over before its time's up (down the slide), they're drawn to one waiting for a
  playmate, or have another go. They stop once their fun's full, or something else is asked of
  them next, or told to (the one on the seesaw gets off first). Children short of fun go and play
  on the playground of their own accord, the Childish keener (`TraitChildish`'s 200).
  `PLAYGROUND_TEST=1` with `PLAYGROUND_WHO`, `PLAYGROUND_WITH`, `PLAYGROUND_OBJECTS`,
  `PLAYGROUND_FUN`, `PLAYGROUND_PIE=1` (tests).
- **Treehouses**, as Generations' `Treehouse` (The Princess and the Pauper Castle, the Kid's
  Clubhouse, the Sci-Fi Hideaway): anyone may "Get in" one, up its ladder with the game's climb
  (a child's `c2o_treehouse_getIn`, a teen or grown-up's `a2o_treehouse_woohoo_getIn`), out of
  sight once inside (the clip's `disappear_sim`) at one of its four places, their plumbob floating
  over its roof (its plumbob slots). Four at most (`kNumberOfOccupants`), and never children and
  grown-ups together: a grown-up getting in calls any children down first ("Ask Everyone to Come
  Down", `AskToComeDown`, from a few metres off with the game's call-over; a Heavy Sleeper asleep
  up there half the time stays put) and waits for them. Children "Play in" it (Fun 60 an hour):
  at one of its windows looking out (the castle's, the clubhouse's with its spyglass, the
  hideaway's with its alien scanner: `Look Out`, in, looping and out, seen at the window), then
  another, a quarter to half an hour at each (`kPlayWithPartDuration...`), never the same twice
  running nor one another child's at; out on the balcony only with another child beside them on
  the second (`RequestBalconyB`, the first played mirrored as the game's `isMirrored`). Its pretend
  game ("Hold Great Feast", "Fight Pirate Invaders", "Explore New Worlds", Fun 60) is played inside
  with its voices, the treehouse sparkling and sounding with it (`thouse_pretend_..._loop` and
  `_plist`), and the children playing up there join in (`AddNext`). Playing together they chat
  (`TryGroupTalk`: company and liking). A child may "Sleep" up there (Energy 21.33 an hour) till
  rested, woken by pretending there. Anything asked of them outside it gets them out first (the
  posture's standing transition): children slide down the clubhouse's slide, the castle's pole, or
  are beamed down from the hideaway (`Repoman.FireTeleportEffect`, a swirl of sparkles); grown-ups
  climb down the ladder (`a2o_treehouse_woohoo_getOut`), one at a time; told to stop with nothing
  else up there to do, down they come. While pretending, now and then a line of the game is shown
  for the one played ("Arrrr! They be attacking from all sides!...": `PlayPretendTns...`, a quarter
  hour apart at least). The children who climb in first have it to themselves (`mAllowedSims`, till
  the last is out): another child below may "Ask to Come Up" (`AskToComeUpA`), stood under its
  window, and the one up there they like best comes to it and answers with the game's clips
  (`c2c_treehouse_askToComeUp_accept`, `_reject`: yes unless they dislike them or the sign keeps
  them out), and up they come to play; or those up there "Invite Up... ›" a child about, there and
  then. Theirs, a sign goes on the door ("Entry Restrictions... ›": "No Boys Allowed", "No Girls
  Allowed" or none, `SetRestrictions`), keeping out the other sort of their own accord always, and
  when asked once one of them's up there; a child let in takes the sign against them down. A child
  up there may "Dump Water on... ›" anyone below (`DumpWaterOnA`): beckoning from its first window
  (`c2o_treehouse_dumpWaterOn_beckon`), the one below called under it and waving up till the bucket
  (its `bucket` prop) is tipped, the water pouring out onto them at the clip's
  `ep4TreeHouseDumpWater` and splashing off (`a2o_treehouse_dumpWaterOn_victim`, a child's own):
  Fun and Hygiene 40 down, Soaked, liking 5 less (one on fire is put out, `HaveWaterDumpedOnExtinguish`,
  and likes them 10 more), a puddle where they stood, and the child's fun of it; given up after
  forty minutes (`kGiveupTimeForSyncedInteractions`). Now and then a child playing up there does so
  of their own accord, the Evil and Mean-Spirited far likelier, on the one below they like least
  (`kDumpWaterOnScoreLtrMultiplier`). Grown-ups may "WooHoo With... ›" or "Try for Baby With... ›"
  someone there (as the social allows, both up it): out of sight together the treehouse shakes
  (`o_treehouse_woohooShake_accept`, the pair's `a2a_treehouse_woohoo_accept`), with WooHoo's liking
  and wishes, a baby one time in four (`kTryForBabySuccessChance`), and a Splinter for each half the
  time ("splinters are a real pain in the rear": `kSplinterChance`, the Unlucky and Clumsy
  three-quarters likelier, the Lucky never), and down the ladder they come. It's one of the
  playground's things (forty minutes in it on "Play on Playground", `kPlayOnPlaygroundDuration`),
  and children short of fun go and play in it of their own accord. `TREEHOUSE_TEST=<instance>` with
  `TREEHOUSE_WHO`, `TREEHOUSE_DO=play|pretend|sleep|getin`, `TREEHOUSE_WITH`, `TREEHOUSE_MINUTES`,
  `TREEHOUSE_CALL=<first name>`, `TREEHOUSE_PIE=out|in`, `TREEHOUSE_DUMP=<first name>`,
  `TREEHOUSE_ASK=<first name>`, `TREEHOUSE_WOOHOO=<first name>`, `TREEHOUSE_BABY=1` (tests).
- **Hopscotch**, as Generations' `HopscotchCourt` (the Hopscotch Court, Hopscotch Asteroids):
  "Practice Hopscotch" alone, "Join" a game going, or "Play Hopscotch With... ›" someone about
  (up to four, `kMaxNumPlayers`; greyed with the game's words, "Maximum number of players
  reached.", "No one to invite."). The players line up beside the court ("Waiting", three to
  four metres off, now and then cheering or excited, `kWaitReactions`); at their turn they go to
  its end ("Hop"), toss the marker to the three and hop it, and hopped cleanly, toss it to the
  six and hop again (the game's `Hopscotch_throw`, `_success`, `_fail`, `_failReturning`, a
  child's `c2o_` own, the clips carrying them along the court). A clean hop's chance is the
  game's: half, and the hopscotch skill's say (−20 to +25) and the Athletic skill's (a child's
  own athletics, up to +20), from its XML tuning; a stumble sets the others laughing. Once
  everyone's had a turn, those who hopped both cleanly win (with others to beat): the game's
  notice and `sting_hopscotch_win`, the winners cheering (`Hopscotch_win_react`, a child's own)
  and a winner's children with them, the rest taking it as the game's `EndGame` has them: the
  Over-Emotional in tears, the Hot-Headed, Inappropriate, Losers and Perfectionists booing or
  fuming, everyone else cheering the winners; with no winner, round again. Hopping is Athletic (a child's athletics), hopscotch and fun practice
  (the turn's tuning: 100, 25, 175 and Fun 50 an hour), company with others there and a little
  liking between them each turn (`kLTRimprovementForPlayingWithSomeone`). Hopscotch and a
  child's athletics are the game's hidden skills: kept, never shown. Children and teens short of
  fun go and play of their own accord. `HOPSCOTCH_TEST=1`, `HOPSCOTCH_WITH=<first name>`,
  `HOPSCOTCH_SKILL=<level>` (tests).
- **Dressing up**, as Generations' Dreamer's Costume Chest (`CostumeChest`): a child at it
  "Transform[s] Into... ›" a Tyrannosaurus Rex, an astronaut, a prince or a princess, each in its
  three colours by the game's words (Red Roaring T-Rex, Moon Walker White, Royal Red, Regal
  Rose...): the lid lifted and the costume taken out (`c2o_childCostumeChest_openCloseBox`, the
  chest's own half with it, `costume_chest_get`), a spin into it (the game's own costume outfits,
  `kCostumeUniformNames`, over their own look, the hood or crown with them), and a moment in
  character. Dressed up, they "Play Pretend" (from the chest, from their own menu, or of their own
  accord when short of fun): wandering three to five metres at a time in the room they're in
  (`kMinRouteDistance`) in the costume's own walk (the T-Rex's stomp, the astronaut's bounce, the
  prince's march, the princess's glide: the game's `RequestWalkStyle`), thinking of dinosaur
  eggs, mammoths and cavemen, aliens, planets and spaceships, dragons, castles and crown jewels
  (`kCostumeTumbnailNames`), playing the part with its idles and voice (`vo_costume_*`); fun, a
  hundred an hour, till they've had their fill. Those about with nothing to do (within 5 m, three
  times in four, `kReactToPlayPretendBroadcasterTuning`, `kChanceReact`) stop to watch: a cheer,
  a laugh or excitement from those who like them, a boo, a pointed laugh or a yawn from those who
  don't and from the Childless at heart, the humourless and the mean (`ReactToPretender`). One
  playing can "Ask To Join ›" (or "Ask To Play Pretend With") another child, who dresses up as
  something of their own (`PickRandomCostumeType`: a girl's crown a princess's) and comes to play
  two or three metres off. A costume stays on till it's time for other clothes; after four hours
  in it (`kTimeToAddChangeSocial`, the XML's) a grown-up may "Ask to Change Out of Costume"
  (`AskToRemoveCostume`, the game's `admonishChild` clips), and the child spins back into their
  everyday clothes. `COSTUME_TEST=<kind>[:<colour>]` with `COSTUME_WHO`, `COSTUME_JOIN`,
  `COSTUME_REMOVE=<first name>` (tests).
- **Strollers**, as Generations' `Stroller` (the Twinbrook Roller, the Air-Strol LX): a teen or
  grown-up "Go[es] on Stroll With... ›" a baby or toddler of the household (the one in their
  arms, or one about, picked up first, out of their crib if need be: `GetValidFollowers`). From
  behind the stroller (its `_route_adult` slot) they put the little one in with the game's own
  clips (`holdBaby2stroller`, a toddler's `holdTodder2stroller` and its second part): a baby
  handed from the hand to the seat (`_ctnm_baby`) as the clips' parent events have it, out of
  sight a moment as the game fades them, a toddler lifted into the footwell (`_ctnm_toddler`).
  Then they push it in the stroller walk (`StrollerWalk`, hands on the handles, the stroller
  playing its own half of each step, wheels turning) out to the street and up and down its
  sidewalk (about the lot when away from home), the little one breathing and looking about in
  it, fretting while a need of theirs is going badly (`happy_idle`, `unhappy_idle`: the game's
  `Cry`). After two hours (`kTimeToStrollInMinutes`), a pressing need, or told to stop (they
  come home first rather than drop the little one), they take the little one back into their
  arms (`holdStroller2baby`, `holdStroller2toddler`) and leave the stroller where it stood. It's
  fun and company for the one pushing (`GoOnStrollSocial`: Fun 200, Social 200 an hour) and for
  the little one (`kToddlerCommodityDeltas`, the XML's: Social 50, Fun 50, Energy 5), and brings
  them closer (`kRelationshipDeltaLTR`); three quarters of an hour of it
  (`kTimeToAddBuffInMinutes`) and the little one's Had a Good Stroll (+10 for three hours). By
  day, one of the household short of fun goes of their own accord now and then.
  `STROLLER_TEST=<instance>` with `STROLLER_WHO`, `STROLLER_CHILD=<first name>|@baby` (with
  `--do Baby`), `STROLLER_MINUTES`, `STROLLER_LOOK=1` (tests).
- **Grime**: toilets, showers, tubs and sinks get dirtier with every use (the game's numbers:
  less after Neat Sims, more after slobs) and look it: the model's own Dirty and Very Dirty
  materials, their dirt drawn over the object's texture (a clogged toilet its Clogged look).
  Once one needs it, "Clean" is offered: the game's scrubbing, with the toilet brush or the
  sponge in hand. Neat Sims clean up on their own; others when it's filthy; slobs never. Kept
  in saves. A stove gets dirtier with every meal cooked on it, more than the bathroom's (the
  game's `StoveCleanable`, its tuned `DirtyIncPerUse` 9), looks it, and once it needs it offers
  "Clean Stove" (the game's `Stove_Clean`: the sponge to the hob and oven door); a Self-Cleaning
  one (Handiness 3) never needs it. `STOVE_TEST=menu|clean` (tests).
- **Toilet etiquette**, as the game's `UseToilet` and its tuning: Sims flush after 95 times in
  a hundred (Neat Sims always, Slobs half the time when told to and never of their own accord),
  and Neat Sims wash their hands at the nearest sink after. A toilet
  left unflushed offers "Flush" (the game's flush clip), gets flushed by anyone but a Slob of
  their own accord, the Neat sooner, and until then counts as mess towards Dirty Surroundings
  for everyone but the Slobs.
- **Idles**, as the game's (its `Idles` tuning, picked as its idle manager picks): Sims
  standing about with nothing to do fidget now and then, an everyday idle (stretching,
  scratching their head), their mood's (a smile and a nod; grumbling when tense), one of their
  moodlets' (yawning when tired, the bladder dance, sniffing an armpit when smelly) or one of
  their traits' (the Neurotic's, the Artistic's, the Grumpy's muttering...), weighted 1, 3, 6
  and 6 as the game weights them; half of those with a thought balloon show it.
- **Facial expressions**, the game's (its `FacialOverlays`): every few minutes a Sim's face shows
  what they feel most, over whatever the body is doing (on the face alone): a smile in a good
  mood, a frown when sad or lonely, a sneer when smelly or in a mess, a scowl when annoyed, wide
  eyes when scared, drooping lids when tired, and now and then the Evil's grin.
- **Reactions**, as the game's (its reaction broadcasters, with its `Reactions` clips), turned to
  face what they react to: near someone smelly (the same room, or in sight outdoors), a sniff
  and a grimace and the Disgusted moodlet while they're about (not the Slobs); at someone
  wetting themselves, shock, or what their traits make of it when they're not friends (the
  Mean-Spirited point and laugh, the Grumpy grumble, the Over-Emotional cry), and the one it
  happened to is Embarrassed only if someone was near; at a death, shock, then tears for someone
  close, a laugh from the Evil or an enemy, or a distressed look, and those left behind grieve
  (a partner Heartbroken, family and friends Mourning). Some moodlets play their own as they
  come: a wipe of the brow when Fatigued, tears of joy at a First Kiss, queasiness, a start when
  Scared, a jolt when Singed. As rain, snow or hail begins, most of those out in it look up at
  the sky. A reaction waits for its Sim to be standing free, then lapses.
- **Jealousy**, as the game's (each social's jealousy level: a flirt low, a kiss medium, WooHoo
  high). Romance within ten metres of someone romantically involved with either Sim makes them
  jealous. A flirt gets a jealous look and costs some liking. For a kiss or more, they walk over
  and *Accuse of Cheating* (the game's social and animations), throw a tantrum, lose 60 liking
  and feel **Betrayed**. The cheater then has five days (spouse or fiancé(e)), three (partner)
  or two (romantic interest) to win back 25 liking. If they do, they stay together; if not,
  the betrayed Sim breaks it off. Caught again while they still feel betrayed, it's over at
  once (the game's own "not interested in fixing this relationship" message). Family and
  friends of the cheater's partner who see it are upset too (Witnessed Betrayal). *Confess
  Cheating* owns up, as a smaller betrayal. *Accuse of Cheating* is offered only against a
  romance who has another romance going.
- **Stink**: green wisps rise off a smelly Sim's armpits, as the game's `stinkAdult` does.
- **Privacy**: while a Sim's using the toilet, the shower or the bath, the room is theirs:
  others set out for anything in it wait where they are, thinking of the bathroom, until it's
  free (giving up after half an hour), and choose another bathroom of their own accord.
- **The game's own socials**, from its `SocialData` (Admire, Gossip, Brighten Day, Talk About
  Weather, Mock, Flatter, Deep Conversation, the Accuse of..., Ask About..., Complain About...
  and Joke About... families and more), each with its tone's effects, the ages and liking it
  asks for, the traits it asks of the one doing it (only the Good Brighten a Day, only a
  Schmoozer Flatters; the Grumpy aren't asked to but won't do some unasked) and of the one it's
  done to, the topics it's offered under (traits': the Evil may Mastermind a Plot, and others
  Accuse them of Being Evil; moodlets': a Sim just fired is asked about work; a pregnancy, a new
  job, a new home; the packs' own topics of a trait: a Night Owl's sleeping in, the Environmentally
  Conscious's recycling, the Avant Garde's obscure music) and its suite's own clips; the packs'
  tables too (`SocialData_EP1` to `EP11`: an Animal Lover Talks About Dogs, the Supernatural
  Skeptic Complains About the Supernatural, Give Massage, Ask How Late Sim Stayed Up), but not those
  needing what isn't here (a treehouse, a far-off town's locals, the future); those sharing a phrase gathered on a menu of their
  own, long menus paged with "More ›". A Mooch moochs money from other households (the game's
  sums, as often doubled or quadrupled) and snacks; a cook can Ask for a Recipe of a cook from
  another household, and learns one from the books at their level. Sims chat with the friendly and funny ones of their own
  accord, as their traits favour. Children have theirs too, in the children's own clips: the
  game's child-to-child, child-to-grown-up and grown-up-to-child versions where it has them
  for the social (a hug, a gossip, cheering up), else its generic talk, with the listener
  nodding along or wincing as it goes down (the grown-up in it talking down to them).
- **Seated talk**, as the game's `SeatedSocialInteractionA`: two Sims sat near each other (at
  the dinner table, side by side on the sofa) are offered the friendly talk the game allows
  seated (its friendly socials that don't need a jig, Chat and Get to Know, Compliment, Brag...)
  and have it where they sit, without getting up: the one talking gestures and talks over the
  top of their meal or show (the game's `a_soc_talkRespond_*_sitting` clips, played on the upper
  body alone) and the other listens (`a_soc_talkListen_*_sitting`), agreeing or not as it goes
  down; then they carry on eating, and it's over once either gets up. Two sat on the same sofa
  can Cuddle (the game's own romantic social, done as its `StartSeatedCuddleA`), taken well or
  not by its rules: they lean in together, an arm round the other, in the game's seated cuddle
  clips (the teens' own), for the best part of an hour or till one gets up, then sit back.
  Cuddling, they can Kiss or Make Out where they sit (the game's `CuddleSeatedKiss` and
  `CuddleSeatedMakeOut`, theirs to have by their romance rather than the talk's turn), back to
  the cuddle after; turned away, the cuddle's over. Two grown-ups relaxing in the same double
  bed can Cuddle there too (the game's `BedCuddle` clips, each from their side of the bed), and
  Kiss or Make Out from the cuddle (a kiss turned away there, they stay cuddled up); in bed
  together the menu's the cuddle and WooHoo. Relaxing in a bed, a Sim can *Daydream* there
  (the game's `DayDream`, offered from relaxing): lying on as they are, they think of the
  household's Sims, one every six minutes, for ten fun an hour till they've had their fill. Sat together, the menu's
  the game's single level of that talk; Sims strike up such a talk of their own accord now and
  then, so a family meal is talked through. Talked to where they sit by someone standing, a Sim
  listens sat there instead of being pulled up into it.
- **Group conversations**, as the game's `Conversation`: two who talk are in a conversation,
  and whoever comes to talk with one of them joins it (two conversations that meet merge). A
  newcomer takes a place in the ring round the group, in its widest gap; the rest, while two of
  them talk, stand turned to the one talking and listen along in the game's conversation idles,
  a little company had by it. They keep it going among themselves a while of their own accord
  (the game's 2 to 4 socials, 3 more after one the player chose), talking from where they
  stand; one who goes off to do something else, or drifts more than 3 m from the rest, has left
  it, and it's over once it's gone quiet. *Invite to Join Conversation* calls someone they know
  over (the game's wave over), and they come and Chat.
- **Conversation topics**, as the game's (its `ActiveTopic`s, for as long as its table has them
  last): what's happened to a Sim lately is talked about, by them or by others with them,
  opening the game's socials under it. A birthday (Announce Birthday; Birthday Congratulations
  from others), a fire (Talk About Fire, for all who were there), a burglar seen, a promotion,
  an engagement, a wedding, a new outfit (Compliment or Mock Appearance), a meal cooked
  (Compliment Cooking; Thank for Cooking from those at the meal, to the cook), cleaning up
  (thanked for it), a day at work (Enthuse About Work; Worry About Work after a bad one), a
  skill come on (Boast About Culinary Prowess...), a swim, money running low, a party thrown
  (complimented or mocked while it's on, boasted or complained of after), a visit (the guests
  Compliment the Home), a novel finished (Praise Written Book), a pregnancy (Announce
  Pregnancy), dirty dishes about (complained of; a mess too, by the Neat); what a Sim's doing
  while they do it and twenty minutes after (Ask: Good Show? at the TV, Compliment Music,
  Ask About Game); grown-ups with children, the household's own, those in the same line of
  work; a Sim's Charisma (its greetings, by their level: Amusing and Flirty, Funny, Hilarious,
  Seductive, Hot); the other's line of work (Enthuse about Science, Joke About the Police,
  Complain About Politicians...). Most are said once between two Sims while they last. Sims bring them up of their own
  accord now and then, as their free will has it (thanking the cook after dinner,
  congratulating someone on their birthday): something mean only from the mean or to someone disliked, something romantic only
  where there's romance.
- **Art**: paintings and sculptures are viewed ("View", for fun): the Sim looks the piece over
  and then shows what they make of it with the game's reactions, by its price and their taste
  (Snobs and the Artistic love fine art, Snobs sniff at cheap art, those who can't stand art
  hate it all and never look of their own accord).
- **Laundry** (Generations), as the game's `LaundryManager` has it, with its clips: where the
  laundry's done, Sims taking off their day's clothes indoors leave them in a pile (or in a
  hamper in the room; slobs drop them anyway, often), two a day each at most (a slob's four).
  Piles are picked up by the Neat at once, others in time; once there's a load, someone does
  the laundry (gathering the piles first): half an hour in the washer, ten minutes in the dryer
  or half an hour on the line. For twelve hours after, whoever dresses is in Fresh Clothing
  (Very Fresh, line-dried or from fine machines); a swimsuit or the bath takes it off, smelling
  does too. Kept in saves.
- **The future's kitchen**: a house with only the Food Synthesizer (Into the Future) eats from
  it, a plate made at the touch of its screen; apartments' trash goes down the trash chute.
- **Puddles**, as the game's: a broken shower, tub, sink or toilet sprays water and spills a
  puddle every quarter hour (four at most, running to the nearest free tile), and a Sim who
  couldn't make it to the bathroom leaves one. They dry up (two hours outdoors, eight on a
  floor) or are mopped up with the game's mop clips (five minutes): Neat Sims do it on their
  own, slobs never. Kept in saves.
- **Unmade beds**: a bed slept, napped or lazed in is left unmade, its covers thrown back, until
  someone makes it ("Make Bed", from beside it, with the game's clips: the covers pulled up,
  smoothed and patted; Neat Sims do it on their own). An unmade bed is got into as it is. Kept
  in saves, as what a fire charred is.
- **Double beds** sleep two, a side each, as the game's couples do: the second Sim gets in on
  the far side, with the game's animations played mirrored (the rig's two sides are each
  other's mirror images, so each bone plays its partner's track, reflected). Sims share a bed
  on their own with their partner, fiancé(e) or spouse. The bed's half of the clip is mirrored
  with it (each of its bones played as its partner across the bed's middle is), each sleeper
  turning back the covers on their own side. Beds are owned, as the game's: a Sim sent to bed
  by the player claims their side (and gives up any other), *Set Bed Ownership... ›* gives a
  side to one of the household, and by free will Sims sleep only where a side is free or theirs
  (or their partner's), hardly ever (the game's tuned ×0.01) in another bed once they've one
  of their own. Kept in saves.
- **The workout bench** (The Exercise Queen): "Pump Iron", for teens and up, in athletic wear:
  on to the bench, then the game's bench presses, leg extensions and pec flys in turn, building
  Athletic.
- **The chin-up bar**, Showtime's `ChinUpBar`: teens and up "Do Chin Ups" (the Daredevil's "Do
  Extreme Chin Ups", a Natural Born Performer's "Do Chin Ups with Flair"), a strength workout as the
  bench's, in workout clothes: up to the bar (`a2o_chinBar_chinUp_start`) and at it as their
  Athletic has them (the low chin ups to level five, middling to seven, high to nine, one-armed
  after: `GetSkillLevelParameterForJazzGraph`), and down; greyed "Too tired to do chin ups!" while
  Fatigued.
- **Jogging**: clicking the selected Sim offers "Go Jogging": out to the street in athletic
  wear and up and down its sidewalk at a jog (the game's jogging clip) for an hour, or until
  they're worn out, then home (and usually to the shower). It trains Athletic, builds fitness,
  and counts the game's six kilometres an hour towards the Marathon Runner challenge. Athletic
  Sims go jogging on their own by day, and some of the town's passers-by jog past in their
  athletic wear (most of them mornings and evenings). The sidewalk they all use runs beside
  the street nearest the lot. Clicking the ground twenty metres off or more, teens and up with
  a level of Athletic can "Jog Here" (the game's `JogHere`: the fast jog from level five), for
  the same exercise on the way; and somewhere a good way off, "Go Here With ›" brings others
  of the household along (one, or everyone).
- **The training dummy and Martial Arts**, as World Adventures' `TrainingDummy` and
  `MartialArts`: teens and up "Practice" on the Sheng Hai Training Dummy (Martial Arts, Fun 45
  and Hygiene -40 an hour, Athletic as they go, `kAthleticSkillGainRateDuringPractice`, and
  shaping up as a workout does), from before it (its `_route_0_N`), into the stance
  (`a_neutral2MA`) and at it as their skill has them, the beginner's loops below level four, the
  intermediate's below seven and the expert's after (`kSkillLevelForIntermediate`,
  `kSkillLevelForExpert`), the dummy spinning to their blows with its half of each clip. Every
  five minutes (`kMinutesPerFailureDiceRoll`) a blow may go wrong, more likely the less skilled
  and the worse their mood (`kChanceOfFailureAtMinMaxSkillLevel`, `...MoodLevel`: nine in ten
  down to one in ten, half each), and they take a tumble (`epicFail`), up again and back into
  the stance. They practise in their karate gi (`ChangeIntoKarateGi`, with a spin), its belt
  their level's (the `Skills` table's outfits, `amMartialArts01`..., none at five or seven, where
  the last is kept; workout clothes before the first level), and a level with a new belt is
  shown off once they're done ("Through tireless training and determination, Jack Bunch has
  earned a new belt!", `CheckOutMyAwesomeBelt`'s `a_react_newMartialArtsBelt`). The Disciplined
  have fun of it (`kDisciplinedTraitMartialArtsFun`), and the Fatigued can't ("Jack is too
  fatigued to practice"). `DUMMY_TEST=1` with `DUMMY_WHO`, `DUMMY_LEVEL`, `DUMMY_NO_FAIL=1`,
  `DUMMY_BELT=<seconds>`, `DUMMY_STOP=<seconds>` (tests).
- **The board breaker**, as World Adventures' `BoardBreaker`: martial artists of level two and
  up (`UnlockBoardBreaker`), teens and older, "Practice... ›" breaking a Foam Board, a Balsa Wood
  Board, an Oak Board, a Thin Stone Block or a Space Rock Block (the board's own material state for
  each, `Board.GetMaterialStateName`; the space rock a model of its own), from whichever of its
  two sides is nearer. In their gi they bow in, set the boards out at its slots
  (`a2o_boardBreaker_swipe`, at its `Board_appear`: as many as they've managed of that kind
  before, another after every few broken, `kBoardBreaksToIncreaseStackSize`, five at most), step
  up (`_start`), ready themselves (the `_loop`s, ten minutes, twenty for a space rock) and strike.
  The chance it goes wrong is the game's (`ComputeChanceOfFailure`, the XML's tuning): thirty in a
  hundred at the board's level, falling away past it (`kFailureDecayConstant`) and rising towards
  a hundred short of it, more in a low mood, less for the Disciplined and a Timber Terminator;
  past the board's mark (`kEpicFailureChance`) it's a hurt hand (`_epicFail`, Hurt Hand!, and
  they're done), else a miss (`_fail`, the board's thud, `bbreaker_fail_...`) or the boards split
  to bits with the game's crack (`_break` at its `Board_break`, `fx_bbreaker_break_...`). Martial
  Arts comes as the board's tough (`kSkillGainRateToPractice`), and Athletic, Hygiene going down;
  the most broken at once of each kind, and the boards broken, are kept in their journal, and
  fifty Oak boards or tougher make them a Timber Terminator, who now and then finds a gem
  splitting a space rock. "Change Board... ›" swaps to another kind there and then ("...is
  currently breaking this type of board."); the Fatigued, those with a hurt hand and those not
  skilled enough can't ("Jack Bunch is not skilled enough to break boards."). Others about may
  "Watch Martial Artist" (Fun 30 an hour, liking 2 every quarter hour), clapping or cheering a
  break and laughing or booing a miss as the game has them (the Friendly, Daredevil and Athletic
  keener to cheer, the Mean-Spirited and Evil to boo, liking either way); the skilled practise of
  their own accord. `BOARDS_TEST=1` with `BOARDS_WHO`, `BOARDS_LEVEL`, `BOARDS_BOARD=<1-5>`,
  `BOARDS_WATCH=<first name>`, `BOARDS_RESULT=success|miss|hurt`, `BOARDS_CHANGE=<1-5>`,
  `BOARDS_STOP=<seconds>`, `BOARDS_PIE=1` (tests).
- **The snake charming basket and Snake Charming**, as World Adventures' `SnakeCharmingBasket`
  and `SnakeCharming`: teens and up "Charm" (Snake Charming 650 an hour, Fun 40). They sit down
  before it cross-legged and take out the pungi (the game's own, its gourd at their lips), lift
  the lid off and set it beside (`a2o_snakeBasket_openLid`, the basket's half with it; at rest the
  lid's on), and play as their skill has them: the beginner's tunes below level four, the
  middling ones below eight and the expert's after (`kNormalAnimLevel`, `kExpertAnimLevel`; the
  better ones to the game's pungi loops). Every seven to twelve minutes the snake may rise
  (`_trans_snakeappear`: one time in ten for a beginner, a third of the time middling, always for
  an expert), the basket's garter snake or King Cobra its own model swaying to the tune as its
  half of each clip has it; else they reach in after it (`_beg_touchSnake_shrug`), bitten one
  time in ten (`_bite`: Hurt Hand!, and they put it away). With the snake out the skilled try a
  kiss atop its head now and then (`_kissSnake_succeed`, four times in ten middling, seven expert:
  Snake Kiss) or miss it, and a King Cobra may bite their face (`_epicFail`: Ouch! My Face!, and
  they're done). An expert with the snake away now and then makes magic of it, a swirl over the
  basket. When they stop the lid goes back on over the snake and the pungi's put away. At level
  eight "Purchase King Cobra (§1000)" trades the garter snake for one (`PurchaseKingCobra`: "The
  basket now has a King Cobra in it.", greyed without the money), kept in saves.
  `CHARM_TEST=1` with `CHARM_LEVEL`, `CHARM_COBRA=1`, `CHARM_FORCE=snake|none|bite|kiss|bitten|
  magic`, `CHARM_STOP=<seconds>`, `CHARM_PIE=1` (tests).
- **The nectar maker and Nectar Making**, as World Adventures' `NectarMaker` and `NectarSkill`:
  teens and up put fruit from their inventory in its bin ("Add Fruit... ›", a stack at a time with
  the game's place-a-grape; "Place Ingredients For... ›" a nectar they've made before, greyed
  "Need the ingredients in your inventory" without the fruit), ten at most (`kMaxFruitInNectar`,
  the XML's), the bin's fruit showing as it fills. Once it's full "Squish Fruit" (else greyed "The
  bin needs to be full before you can squish"): into swimwear with a spin and up into the tub,
  stomping half an hour (`kSquishGrapesTimeMinutes`; Nectar 450 an hour, Fun 15), the fruit turned
  to the game's bubbling juice; stopped part way, they pick up where they left off. "Make Nectar...
  ›" (squishing first if it's still to do; greyed "Remove Nectar bottles before making more")
  offers Basic, and from level four Concentrated, seven Mass Produce and nine Extended Nectaration:
  half an hour at the controls (Nectar 900 an hour), then the machine runs two hours with its own
  pressing and sound (half as long again extended), and three bottles come out (a bottle fewer
  concentrated, two more mass produced, one more for a Nectar Master's two hundred bottles), named
  in the game's "Name Your Nectar" box, the blend judged as the game judges it ("This Nectar blend
  is great!..."), the name suggested its two main fruits' ("Apple Lime Nectar") or the one they
  gave that blend before. A bottle's worth is the game's sum: the fruits' nectar values
  (`Nectar_Value`) times a third, times the maker's skill (three quarters at level 0 to one and a
  half at 10), the fruits' average quality (`kQualityLevelMultiplier`), how well they go together
  (each blend's own multiplier, drawn from its fruits' hash with .NET's random numbers as the
  game's `CalculateHashMultiplier` does: half to one and three quarters), the style's and Flavorful
  Feet's (forty batches squished, a tenth more). "Take Nectar" takes the bottles into their
  inventory ("Week: 1 - Apple Lime Nectar", a bottle in hand as they do), where they're worth four
  in a hundred more each day (`kAppreciationPercent`), their quality rising with it
  (`kQualityValueThresholds`), to sell, or to open for "Taste Nectar" (`ServeNectar`'s taste): a
  glass drunk as they've come to drink it (a sniff at first, a swirl after ten glasses, a snooty
  connoisseur's after thirty, a Snob always, the Insane any way at all, a disgusted face for a
  connoisseur's foul one), Sugar Rush, Good Nectar or Bad Nectar as good as the bottle
  (`kQualityBuffMoodLevels`: a Snob only pleased by a fine one, the more for it), a master's flame
  fruit nectar's Warm Fuzzies and lifefruit nectar's Full of Life (and a day younger), and what they
  make of it ("All nectar tastes the same to me." to "Delicious!  This is oaky with a strong hint
  of honey.", the bottle's own notes). The six best nectars each Sim's made are kept, their journal
  counts the bottles, batches and fruit, and the maker's fruit, batch and bottles are kept in saves.
  `NECTAR_TEST=1` with `NECTAR_FRUIT=<produce>/<tier>*<n>,...`, `NECTAR_LEVEL`,
  `NECTAR_DO=add|squish|make|take|all|taste`, `NECTAR_WORTH`, `NECTAR_FAST=1`, `NECTAR_PIE=1`
  (tests).
- **Photos with the phone**, as the game's `PhoneCell.TakePhoto`: children and up "Take Photo"
  from the phone, and the view goes to their eyes (`ActivatePhotographMode`), the Sim and their
  plumbob hidden, the walls up and the interface away, framed by the game's own screen grab
  (`ScreenGrab`'s "Capture Image": the phone's green viewfinder, the world outside it dimmed by
  its shade, "Press C to capture, and Z and X to zoom in and out."); they look about with the
  camera's keys or a drag and zoom with Z, X or the wheel, C takes the picture (the phone's
  `ui_camera_photo` click) and Escape puts the phone away, the camera back where it was. The
  picture is what's inside the viewfinder, kept beside the saves, and becomes a photograph in
  their inventory: "Untitled" (the game's `InitialTitle`), worth nothing (a phone's camera earns no
  Photography), its own picture on its tile, to give a title ("Name...", the game's "Name
  Photograph" box), sell, or hang on a wall in the game's little photograph frame
  (`PhotographFrameSmall`, in its `frameWall` state), the picture in it, in hand in Buy mode and
  where it hangs, kept in saves. `PHOTO_TEST=1` with `PHOTO_CAPTURE_AT=<seconds>`, `PHOTO_YAW`,
  `PHOTO_PITCH`, `PHOTO_ZOOM`, `PHOTO_HANG=1`, `PHOTO_PIE=1`, `PHOTO_PHONE=1` (tests).
- **Still lifes at the easel**, as the game's `PaintStillLife`: from Painting five an easel's
  menu has "Paint Still-Life", and "Paint Stylized Still-Life... ›" with Genius, Insane and
  Somber as the game unlocks them (`SkillOwnerCanPaint`: level six and the Artistic, Genius,
  Insane or Grumpy trait for each, Somber for anyone at nine, Genius after a masterpiece). At the
  easel the same screen grab comes up as the game's "Capture Subject" ("Press C to capture and I
  to change the size of the portrait..."), the world dimmed outside its gilt frame, small, medium
  or large, the camera kept on the painter; C captures what's in the frame and they paint it on
  the canvas that frame's for (`CanvasSizeForScreenGrab`), the canvas time as any painting, its
  worth and quality (fine, brilliant, a masterpiece) as any of theirs. The picture's painted in
  its style: brushed into strokes (the quietest corner about each point), plain and a touch
  richer, a genius's few bold tones, the insane's colours turned about, or the somber's grey-blue
  gloom; it shows on the canvas as they paint, on its tile in their inventory and wherever it's
  hung, kept in saves. `PHOTO_TEST=1` with `PHOTO_STILL=basic|genius|insane|somber`,
  `PHOTO_LEVEL`, `PHOTO_FRAME=<0-2>`, `PHOTO_FAST=1` (tests).
- **Portraits and paintings from memory**, as the game's `PaintPortrait`, `PoseForPortrait`,
  `MemorizeScene` and `PaintFromMemory`: from Painting seven an easel's menu has "Paint Portrait
  of... ›" with everyone about the lot but babies; the painter goes to the easel and whoever's
  chosen to stand before it across from them, turns to the painter and poses ("Pose for
  Portrait", an idle), and once they're there the same "Capture Subject" grab comes up with the
  camera locked on the sitter's face (`GrabPortrait`'s `LockOnObject` at the age's
  `kPortraitOffset`), the painter and easel faded out of the way; captured, the sitter's let go
  and the portrait's painted from it as a still life is. From Painting eight the phone has
  "Memorize Scene": the grab, framed by the player with the Sim faded out, kept in mind (the last
  one, in saves), and the easel's "Paint from Memory" paints it straight on the canvas it was
  framed for. `PHOTO_STILL=portrait|memory|menu` (tests).
- **Cameras and Photography**, as World Adventures' `Camera` and the `Photography` skill: the
  SnapTastic Flimsy-Cam, the ChannonTec Outlaw SE and the Hikon QX40di Gladiator are bought and
  put on the lot, "Put In Inventory" (the game's swipe), and from the inventory children and up
  "Take Photo" with one: the view goes to their eyes as with the phone, framed by the game's
  photography grab ("Take Photograph", its info panel's mode, size and price a shot and the shots
  the household's funds will pay for, the camera controls at the foot, the keys there's nothing
  more to choose for dimmed). F turns through the modes the photographer has (Color, Black &
  White at two, Sepiatone at four, Classic Vignette at eight), I through the sizes they have and
  the camera takes (Small Portrait, Medium Landscape at two, Large Portrait at five, Panorama at
  ten; the cheap camera only the small, the middling up to the medium), each in its own frame,
  laid out for a widescreen as the game lays it out (`AdjustWindowForNewRes`), and Z and X zoom
  as far as the camera does (the cheap one not at all till level six's zoom upgrade); with
  nothing more to choose, the game's word ("You don't have any photo filter options. Try gaining
  more photography skill."), and with no money for a shot, "You don't have enough money to take
  a photo.". C takes it, the camera's own shutter (`ui_photo_take_chp`, `_med`, `_exp`), the
  shot's price paid (the game's base, the size's, the mode's and the camera's); the picture's
  toned in its mode and, as green photographers do (`FlipCoinForPhotoFailure`: three in four at
  level nought, none at ten), now and then spoilt (a gnome peeking in, a finger over the lens,
  blurred, pixelated) with the game's sting. It's a photograph in their inventory worth what the
  camera, their level, its size and mode make it (a spoilt one a tenth, a Photographer's Eye's a
  quarter more), hung in the size's own frame, and Photography learnt for it (a quarter faster
  with a Photographer's Eye). The camera's menu also has "Settings... ›" with "Set Default Size...
  ›" and "Set Default Mode... ›" (out of reach "Your Photography Skill level is too low to take
  photos of this size.", the one set "This is the current setting."), kept in saves, and "Sell
  All Photos (§n)..." and "Erase All Photos...", asked first as the game asks. The layouts'
  `ProportionalLayout` is read for it (the camera controls kept to the middle at the foot).
  `PHOTO_TEST=1` with `PHOTO_CAMERA=<camera>`, `PHOTO_LEVEL`, `PHOTO_SIZE`, `PHOTO_STYLE`,
  `PHOTO_SPOIL=gnome|finger|blurry|noise|none`, `PHOTO_PIE=1`, `PHOTO_MENU=<label>[>...]`,
  `PHOTO_PLACE=1` (tests).
- **Photography's subjects**, as the game's `PhotographySubjects` and `SubjectScoringFunctions`:
  what a camera's aimed at is scored against each of the `Photography` table's four hundred-odd
  subjects (each row's blanks its first row's) by the subject's own method: the things in the
  frame (the share of it each covers, their outlines on the screen, those behind the house's
  walls or far off left out) by their classes and catalogue names (a couch, a TV, the garden
  gnomes, the town's rabbit holes), the plants by kind, the Sims by who and what they are and do
  (the maid, the repairman, the police, a ghost, a career's top, their running interaction as
  the game names it — chess, fishing, painting, making out — eating or cleaning, sitting,
  swimming, carrying a child, jogging, their moodlets), what they are to the photographer (a
  relative, their child, their spouse, a friend, an enemy, a housemate) and to each other
  (friends, lovers, enemies), the hour and the lot, and the subjects made of others
  (`Op_And`, `Op_All`, `Op_AtLeastOne`, `KeyObjectCount`: two of my friends, lovers at night, the
  maid at work, a still life of three to six things). The best, scaled by its collection and
  twenty times over if the photographer's never caught it (ten if not today), is the photo's
  subject, named under the frame as they aim ("My Child (Family and Friends)", the collection
  named once the photographer's level shows it). Taken, a new subject adds its skill points to
  Photography's and its simoleons to the photo's worth (half the first time each day), its
  collection makes it worth more (more again once complete), the photo's titled as the subject
  ("My child:Arlo Bunch"), and the game says what it was ("You captured "My Child," that's a new
  subject worth §8! There are only 9 subjects left to complete the "Family and Friends"
  collection. Have you tried to capture "My Grandchild" yet?", "New Today: ...", "Why don't you try
  capturing something a little different?", a collection's completion with its sting). Each
  photographer's captures are kept in saves. `PHOTO_DEBUG=1` logs what's seen (tests).
- **What Sims do for who they are**, as the game's `TraitFunctions`, on their own menu and by
  free will: the Insane "Talk To Self" (half an hour yelling at and mocking nobody, the game's
  own clips, for fun and company); the Neurotic "Freak Out" (teens and up, then Tranquil for
  eight hours, and anyone who sees it shocked); the Dramatic "Fake Passing Out" on the floor
  for ten to thirty minutes; a Natural-Born Performer's "TaDa!" (those about cheer and are
  Drawn In; Born To Do This an hour for each who did). `TRAIT_ACT=talk|freak|fake|tada` has
  the selected Sim do one (a test). From the ground's menu, a Genius can *Contemplate
  Surroundings* (the game's `Contemplate`: something of worth within three tiles, eight minutes
  turned to one of them, thinking of it, with the game's clips, then Fascinated; not while still
  Fascinated), and a Neat Sim at home indoors can *Clean House* (`NeatTraitCleanHouse`): the
  nearest dirty dishes, unmade bed, puddle or grimy fixture seen to, then the next, till there's
  nothing left (`CLEAN_HOUSE=1`, `CONTEMPLATE=1`: tests). The pie menus and the queue name
  interactions as the game's strings do ("Take Out Trash", "Have Drink", "Solve the Unsolvable",
  "Change Outfit..."). A Neurotic who's used a sink, the stove or a fireplace is,
  one time in ten, Feeling Anxious about it an hour later (the game's `CheckForNeuroticAnxiety`
  and its tuning: "Feeling Anxious About Faucet", one worry at a time); Check Sink, Check Stove and Check Fireplace are
  theirs alone, with the game's `a2o_trait_neurotic_check` clips, and leave them Feeling Calm
  for three hours, the worry gone. They check what they're anxious about by free will, and
  now and then anyway once they're no longer calm.
- **Kleptomaniacs**, as the game's `SwipeSomething`: from seven in the evening till six in the
  morning, out on any lot but their own, the ground's menu offers "Swipe Something": a thing
  within six tiles that the catalogue lets be stolen (its OBJD's flag), on that floor and in
  that room, while no one else is in the room; three a day. They walk over and pocket it with
  the game's animation, and it's in their inventory, to put down at home or sell (the lot has
  its own back when it's next opened). Their free will has them at it whenever they can, and
  anyone come into the room meanwhile likes them less and knows them for a Kleptomaniac. A day
  of work or school brings something home one time in five (worth up to §350 a career level,
  or §500 from school). What's swiped stays marked so in the inventory (the game's `Thief`),
  apart from what's theirs, and the mailbox's *Return Stolen Item... ›* lists it: the one picked
  is posted back (the mailbox's `Put Mail`) and the Sim is Returned Stolen Property (+15 for
  eight hours, the game's `ReturnedStolenObject`). `KLEPTO=1` makes the selected Sim one who
  swipes all they can, `RETURN_TEST=1|menu` gives one back (tests).
- **Walk styles**: each way a Sim goes is gone in the game's walk style for it, by the game's
  own rules: about their business on their own lot they walk; sent across it, they hurry (the
  fast walk) the long ways; elsewhere the further the faster, from a walk to a fast walk, a
  fast jog and a run (10, 15 and 30 m on; a child's 5, 10 and 20, an elder's 15, 25 and 45),
  going of their own accord by chance up to that. Children walk or run, the fatigued don't
  jog, the athletic (skill 5) run flat out, and the heavily pregnant waddle. Each style is the
  game's clip, played in step with the Sim's pace so their feet stay planted (the paces
  measured from the clips themselves: a walk 1.8 m/s, a run 5.7).
- **Seasons and weather**, from the Seasons pack's own tuning (its `Seasons` table and
  SeasonsManager's managers): summer, fall, winter and spring come round a week each, the days
  shorter away from summer (the sun up later and down earlier), with the season, its day, the
  temperature and the weather under the clock. Temperatures run between the season's lows and
  highs for the morning, noon, evening and night, warmer or cooler from day to day. The
  weather comes by its chances in the season among the temperatures it comes at: sun, rain,
  snow, fog and hail for their hours, rain and snow light, moderate or heavy. Clouds gather
  and the light dims under them; rain streaks down round the camera, snowflakes drift and
  hail pelts; precipitation is clipped below indoor ceilings using triangle-aware shelter
  masks for the home and visited lot, including rotated buildings and raised floors.
  Fog closes in; heavy rain brings lightning, the sky flashing and the game's
  thunder after, sooner the nearer the strike; and the game's rain, snow, hail and wind loops
  play, with the seasons' own birdsong when it's dry. Rain wets the ground and the roads
  (darker, glossier) and melts snow, which settles when it snows (frost first, the ground
  white as it deepens) and melts as it warms, all at the game's rates. Trees turn orange, gold
  and red in fall and drop their leaves, bare through winter until spring (the conifers and
  palms stay green), and frost over in the snow. Sims feel it: out of doors their temperature
  heads for the world's (indoors back to comfortable), with the game's Getting Chilly, Teeth
  Chattering, Frostbitten, Getting Warm and Sweating Profusely moodlets, and out in the rain
  long enough they're Soaked; in rain and hail they leave what's out in it alone. Out in the
  cold (below 50°F) they put on the pack's outerwear (coats, parkas, snow pants, boots,
  snowsuits; an Outerwear outfit chosen in Create a Sim and kept in saves) and take it off
  again indoors, and the townies walking by wrap up too. Out in the snow (from the ground's pie
  menu) Sims build snowmen, rolling and patting their three balls and giving them a face as
  the snowman grows, and lie back to make snow angels, both melting away with the snow (and
  knocked down or stomped out, if they like); out in snow or rain they catch flakes or drops
  on their tongues; and through fall leaf piles gather on the home lot every ten to twelve
  hours, to play in, jump into and rake up. All with the pack's own objects and animations.
  Each season has its holiday, as the game's: Love Day, Leisure Day, Spooky Day and Snowflake
  Day, two days before the season ends; word of it the day before, and on the day at five in
  the morning its sting, the game's own notice and its moodlet for everyone (Spring Fling,
  Summer Fun, Spooky Time, Holiday Cheer), no school, and work a paid day off (and on
  Snowflake Day, three times in four, a holiday bonus of days' pay, more for good work, in the
  game's own words); on Snowflake
  Day Sims take more warmly to every social, and on Love Day to romance. After heavy
  snow (within twelve hours, with the ground's snow at least medium) it's a snow day: the
  game's notice and sting, and no school. The season
  and the weather are kept in saves; the World Adventures destinations have none.
- **Pets**, from the Pets pack: cats, dogs, little dogs and horses (and their young) in the
  game's own bodies on their own skeletons, each in one of the game's 233 breeds (its coat
  painted from the breed's colours and markings through their masks over the fur's shading,
  with its tail, ears or mane), moving with the pack's own animations: walking, standing
  about looking round, sitting, lying down, asleep. A stray cat and dog wander the sidewalk in
  front of the lot by day, stopping to sit or lie about, and curl up asleep at night. The
  premade households' pets come home with them (Appaloosa Plains' cats, dogs and horses: the
  Lionhearts' four cats, the Johnsons' two horses...), each in a breed of its kind, and potter
  about the lot (the horses out of doors, swishing their tails and pawing the ground), kept in
  saves. Clicking a pet offers what the pack has Sims do with it (pet it, let it sniff a hand,
  praise it, hug it, feed it a treat, scold it; rub a horse's neck): the Sim walks up to it,
  the pet stops and turns to them, and the two play their sides of the game's animation
  together (kneeling to stroke a cat, which looks up at them), for the Sim's fun and social.
  Grown-ups can adopt a pet by phone (a cat, kitten, dog, puppy, little dog, horse or foal, for
  its fee): one of the game's breeds of its kind comes home with a name of its own.
  Pets grow up and grow old as the pack's `AgingManager` tuning has them (at the normal
  lifespan, seven days to an aging year: a kitten or puppy a week, a foal not five days; a dog
  grown twenty-five days, a cat twenty-eight, a horse thirty-five; an old dog at least fourteen
  more, a cat or horse seventeen; all stretched or shortened by the lifespan picked), each
  coming home a little way through its stage, the household told the day before. Growing up
  plays the game's age transition (the young one's half, the pack's sting for it, the grown
  one's half), and it's a grown cat, dog or horse of its own coat, keeping its traits, needs and
  bonds; one neglected as it grew (its mood, energy, hunger, company, fun, claws or chewing, a
  horse's exercise below the game's thresholds, weighed as `CheckForAdditionOfNegativePetTrait`
  weighs them) comes out of it with a bad trait. Growing old has the elder's half (`ec_`,
  `ed_`, `eh_`), and an old pet walks the pack's `elderWalk` and is shown as an Elder Cat or
  Dog. Past its least span an old pet has the game's daily chance of passing away: it lies
  down, the Grim Reaper appears and plays with it a last time (the pack's `death_friendly`
  socials: a stick for a dog), it fades away and he raises its tombstone (the pack's feline,
  canine or equine one), and the household mourns; pets' tombstones are kept in saves, ages
  too. `PET_AGE_TEST=<name>:<grow|old|die>` (tests).
  The household's pets have needs, as the pack's `Motives` tuning has them for each species
  (hunger, bladder, energy, social, hygiene, fun; a cat's urge to scratch, a dog's to chew, a
  horse's thirst), and see to them themselves from what's bought for them, with the pack's own
  clips and rates: eating from a pet bowl (eight bites, Hunger 200 an hour; a bottomless bowl
  never empties), a cat's litter box (Bladder 700 an hour, dirtier for each use, a filthy one
  put off for the floor four times in five, cleaned out by the household), else out into the
  yard (a puddle where it's on a floor; indoors after all five times in a hundred, thirty for
  the young), sleeping in a pet bed or dog house (or curled up on the floor), the scratching
  post, the chew toy, the water trough, grazing, grooming; a horse with a box stall eats at its
  hay rack (the pack's `EatHay`: Hunger 100 an hour, its head at the rack), naps in it (Energy 24)
  and pees in it, each a dirty spot (five and it wants cleaning, as `kPointsBeforeDirtyLow`), and the
  household mucks it out with the pack's pitchfork in hand ("Clean Stall"). Bored pets play with
  their toys, as the pack's toy classes have them, each with its own clip and the toy playing its
  half: a cat bats its ball or catnip mouse about (`CatToy.PlayWith`: pounce in, rounds of play,
  Fun 25 an hour) or hides in the kitty bag (in through its opening by the clip's `world_offset`,
  turned to peek out, a while, then out again: Fun 15); a dog pushes its Biscuit Ball with its nose
  (`DogBall.Chase`: Fun 100), the ball rolling off five metres as its half has it and the dog
  running after it to push it again from the side it can roll on from (never through a wall or off
  the lot), missing it now and then (`kChanceToFail`, one in ten); a restless horse nudges, bites
  and throws or sits on its Happy Horse Ball (`HorseBall`: HorseExercise 100), the ball rolling off
  nine metres; a dog with no chew toy chews a cat's toy (`CatToy.Chew`). A grungy cat or dog walks
  into the pet hygienator (`PetHygienator.Wash`: Hygiene 200 at once), turns round in it as its arms
  wash and dry it, and walks back out clean, the machine folding its arms away after
  (`o_petHygienator_pose`). Pets are moved by their clips as the game moves them: each set of clips
  from the anchor it began at (its jig or slot), the clip's `world_offset` helper the anchor seen
  from the animal, undone. `PET_TOY=<catalogue
  name>`, `PET_TOY_AT=<x>,<z>`, `PET_WHO=<pet>`, `PET_NEEDS=bored|restless|dirty` (tests). A teen or older bathes the
  household's grown cats and dogs in the house's tub (the pet's menu's Bathe, the game's `BathePet`):
  kneeling at the side of the tub that can be reached (its `BathePetHumanSlots` for a dog, the dog
  coming up to its `BathePetDogSlots` beside them and hopping in; a cat or little dog lifted in;
  a shower over a tub or a corner tub from its one side; a tub against a wall from the room's),
  the pet coming up the stairs to one upstairs and back down after; then the pack's `BathtubPets`
  clips for the Sim, the pet and the tub together (the water rising), the pet moved by its clips'
  `world_offset`: in, washed until clean (Hygiene 200 an hour, the Sim's falling as much, at least
  `kBatheMinTime`), out and dried off with the hair dryer. A Hyper or Aggressive dog makes a bad bath
  of it half the time (its own loop, half as fast); a cat scrambles out half the time, liking the Sim
  the less for it (`kCatFailLTRDecrease`). Grown-ups bathe a grungy dog of their own accord.
  `PET_BATH=<pet>` (tests). Sims' petting and praise are company
  and fun for them. The household's grown-ups fill a bowl down to three bites of their own
  accord (§25 a bite it's short, as the game's `FillBowl`), or from its menu, and pets let it
  be known what they need in thought balloons. Pets' needs and bowls' food are kept in saves.
  The household's pets have the game's own skewer beside the Sims' (photographed by the
  portrait studio, a face each, ringed in how they feel), their name and the pack's names for
  what they need on hover ("Muffin (Cat) · Hungry, Itching To Scratch"); each skewer's rod is
  as long as its faces, as the game's `PopulateSkewer`. A pet's face clicked selects it, to be
  played as the pack lets you (a second click takes the camera to it): its picture on the bust,
  its needs on the motives panel in its species' own words (the game's `SimOccultInfo`: a cat's
  Scratch, a dog's Destruction, a horse's Exercise and Thirst), and the world's clicks its own:
  the ground "Go Here", its bowl "Eat" (greyed while it's empty), its bed or a horse's stall
  "Sleep" (and "Eat Hay"), a litter box, scratching post, chew toy or water trough what it does
  there, a toy of its kind's "Play"; off it goes and does it with the pack's animations, the
  need filling as when it sees to itself. The HUD's panels are the pet's while it's played, as
  the game's are: Simology its name, sex, age (its species' icons, the days of its stage) and
  traits (no favourites or zodiac); Skills its own (a dog's Tricks, a horse's Jumping and
  Racing, Hunting); Relationships the Sims and pets it knows and how fond of each it is;
  Inventory what it's caught or found, to give to the family. A Sim or another pet clicked offers the pack's socials
  for its kind (`SocialData_EP5`'s, by who gives them and to whom, and as fond of a Sim as each
  asks: Sniff and Nuzzle for all; a dog's Lick, Bark At, Growl At, Pee On; a cat's Mark, Attack,
  Hiss At; a horse's Kick and Bite At; a young one's Tackle of a child; with pets, Goof Around,
  Groom, Pounce), given as it gives them of its own accord, the Sim leaving what they were at of
  their own accord for it (a horse turning its rump to kick). `PET_CONTROL_TEST=<name>:<x>,<z>`
  or `<name>@<whom>[:<social>]` (tests).
  Pets come to like each other as they nuzzle, groom and play (the household's starting where
  family does), and a grown cat or dog fond enough of one of the other sex of its kind (a dog
  and a little dog together: the pack's `Pet Woohoo`, its liking of 40) can "Try for Kittens" or
  "Try for Puppies" with it when there's a pet house on the lot (a horse "Try For Foal" at a box
  stall). If the other's fonder still (60) the two go to the pet house and back into it, the
  pack's `soc_woohoo` clips for both and the house's own; if not, it just sniffs them. Then the
  game's chance of a pregnancy (`kPregnancyChance` 60, the conception sting): it lasts the game's
  two days (`kHoursOfPetPregnancy` 48), known twelve hours in ("Looks like Pickles is pregnant!
  Prepare for kittens!"), her company, fun and hygiene kept full from then and her aging waiting.
  Her time come, she lies down whining (a mare stamps) and the young come: one to four (the
  game's .8, .3 and .1 chances; a foal alone), as many as the household has room for (six pets,
  ten in all), each a kitten, puppy or foal of its mother's or father's kind and breed, its coat
  theirs, some of their traits, fond of her; they lie by her a while. The family's delighted (New
  Kittens, New Puppies or New Foal, +80 for a day) and cheers. A foal's named there and then
  ("Congratulations on a new foal!"); kittens and puppies are "Kitten 1", "Puppy 2"... till a Sim
  names them ("Name Pet" on their menu). Pregnancies and the unnamed are kept in saves.
  `PET_LITTER_TEST=<pet>@<other>` or `<pet>:due` (tests).
  Cats and dogs hunt, the pack's Hunting skill (`CatHuntingSkill`, `DogHuntingSkill`). A cat
  goes out ("Locate Prey..." on the ground's menu, or of its own accord when bored, a Hunter
  sooner), sniffs the air about a quarter of an hour (`ac_hunting_locatePrey_sniffAir`) and finds
  one of the pack's minor pets its Hunting reaches, weighted as the `MinorPets` table weighs them
  by level (`MinHuntSkillLevel`, `MinHuntWeight`...), more likely the better it is (30% to 80%;
  else a feather or a maple leaf it takes for prey); stalks up (`ac_startStalk`, `ac_stalk`),
  pounces (`ac2o_hunting_catch`) and catches it as often as its Hunting says (30% to 80%):
  hungry it eats it, else it's in its inventory; or it's scared off (a Skittish cat more often,
  an Adventurous never), the prey gets away (a Clueless one more often) or all it catches is a
  colorful feather, a bit of snake skin, a maple leaf or an empty chip bag, each with the game's
  words. A dog sniffs out collectables ("Sniff Out Collectable": the ground sniffed,
  `ad_huntingSkill_sniffingGround`) and digs one up (`ad_digStart`, `ad_digLoop`, `ad_digStop`,
  the pack's dug hole left a while): a gem, some metal or a rock, the rarer the better its
  Hunting, or something...interesting. Both learn Hunting as they go; kept in saves.
  `PET_HUNT_TEST=<pet>[:<level>]` (tests).
  A cat's catch, out cold in its inventory, may be "Present To..." someone (`PresentTo`: the
  family about the lot, toddlers and up, or anyone it knows within ten metres; greyed "There are
  no valid Sims nearby." with none): it takes it up in its mouth (`ac2o_prey_pickUp`, the catch's
  tail or feathers showing, the game's `accessoryCatHunt...`), carries it over and puts it down a
  metre off at their feet (`kDistanceFromSimToPresent`, `ac2o_prey_putDown`), out cold on the
  floor (`catHuntRodent`...), going after them again if they've moved on. Within ten metres they
  react: half the time they pet the cat for it (`kHumanBaseChanceToPetCat`: the Slob a fifth
  likelier, the Snob a fifth and the Neat three-tenths less, three-tenths likelier where the cat
  likes them 30 or more; the pack's "Pet"), the cat liking them 20 more; otherwise they retch at
  it (`ReactToPresentedObject`'s Retch) and it likes them 10 less. Or it's to "Drop Somewhere": by
  its bed four times in ten, by a plant four in ten, else anywhere about (`kChanceToDropAtBed`,
  `kChanceToDropAtPlant`). Of its own accord a cat with a catch now and then presents it to one of
  the family, the one it likes best seven times in ten (`kChanceOfAutonomyChooseHighestLTR`), or
  drops it somewhere. A catch on the floor is "Put In Inventory" by a Sim (the game's swipe, to keep
  or sell), "Eat"en by a cat or dog (`PetEatPrey`: ten minutes a cat, five a dog, with the pack's
  eating clips; a bird Tastes Like Chicken to a cat), a hungry one of its own accord, or "Put
  Away" by a cat into its inventory again (`PetPutInInventory`). Kept in saves.
  `PRESENT_TEST=<cat>` with `PRESENT_TO=<first name>|drop|pie`, `PRESENT_NEAR=1`, `PRESENT_PREY`,
  `PRESENT_THEN=eat|away|pocket:<first name>` (tests).
  Pet rocks, the pack's `PetStone` (the Essence of Pure Love Rock, Sir Bricks-a-lot Jr., the Gonk
  Rock): children and older "Play with" one (Fun 50 an hour): it's picked up (`a2o_petStone_play_start`,
  a child's `c2o_`), cuddled, kissed, talked to and tossed up (the pack's loops), its picture in
  their thoughts, till they've had their fun or are told to stop, then kept in their inventory
  (`stop_normal`). Every minute of it there's a one-in-ten chance it slips (`kPercentChanceDrop`)
  and breaks on their foot (`stop_drop`): Hurt Foot (-25 for three hours), the sad sting
  (`sting_pet_stone_sad`), and bits of rock left on the floor by its name (`PetStoneBits`), cleaned
  up as ash is. "Pick up {name}" puts one in their inventory with the game's swipe; from there it's
  played with ("Play with {name}") or put down at their feet ("Put down {name}"). Bored, a Sim may
  play with one about of their own accord, a Loner sooner (`TraitLoner`'s 200).
  `PETSTONE_TEST=<instance>` with `PETSTONE_WHO`, `PETSTONE_DO=play|pickup|pocket`,
  `PETSTONE_NO_DROP=1`, `PETSTONE_MINUTES`, `PETSTONE_PIE=1` (tests).
  Pets have moodlets and a mood as Sims do, the pack's own buffs: their needs' by the game's
  `Motives` triggers for each species (Hungry from -36, Very Hungry -40 from -61, Starving -80
  from -81; Has To Pee, Sleepy, Tired, Exhausted, Lonely, Desolate; Grungy and Smelly for the
  grown; a cat's or dog's Strained and Stressed, and Entertained (+25) and Having a Blast (+40)
  as its fun runs high; a cat's Itching To Scratch and Claws Out, a dog's Pent Up and Going
  Nuts, a horse's Restless, Frustrated, Thirsty and Dehydrated), Squeaky Clean once washed till
  it's grubby again, Purrfectly Manicured, Well Rested at full energy; what's done to them
  (Loved, +25 for an hour, petted, hugged, smooched, its belly rubbed or brushed; Brushed;
  Praised; Scolded; Hygenic Hooves; Good Dog for a trick done on command; Nothing But Air for a
  clean jump from Jumping 5; Tastes Like Chicken for a bird caught and eaten; Pregnant while it
  shows; New Kittens, New Puppies or New Foal for mother and father; Training Fatigue while it's
  worn out). What pets do leaves Sims feeling it too: Kicked by a horse (-15 for a day), Marked by
  a cat (+10), Shredded Dignity from a cat's attack. A pet's moodlets show on the moodlet panel
  with it played (the game's names, icons and words, in its sex), its mood on the meter and
  round its face on the skewer, and a horse throws its rider as its mood (the game's
  `MoodValue`) turns foul. Timed ones are kept in saves. `PET_MOODS=<pet>` (tests).
  A kitten or puppy within five metres can be cooed at ("Awwww", the pack's `Awwww`: the Sim
  turns to it and bends down to it, `a_pupiesandkittens_awww`), a little fun the first time and
  Kittens! or Puppies! for an hour; Sims do it of their own accord now and then, the Good and
  those who love animals more often. `PET_AWWW=<pet>` (tests).
  Hitching posts (the pack's `HitchingPost`) have two places for a horse, hay and a trough
  before them: up on a horse, "Tie Up" rides it in straight at a free place, the rider gets off
  and it's tied there, a rope from its halter to the post's ring; on foot, "Tie Horse to Post ›"
  calls one of the household's horses over (`social_callOver`) and ties it; "Untie" (the horse's
  menu) or "Untie Hitched Horse ›" (the post's) frees it. Tied, a horse stays put, eating the
  post's hay and drinking from its trough as it needs (the game's `EatHay` and `Drink`); wanting
  what the post can't give it (sleep, the bathroom, company, a run) it breaks the rope and is off
  (`BreakRope`, `ah_hitchingPost_breakRope`). Both places taken, the post's "Tie Up" is greyed
  with the game's words. Troughs' water (a hitching post's, a water trough's) is drawn as water.
  `HITCH_TEST=<horse>` with `HITCH_NEEDS=hungry|break`, `HITCH_RIDE=1` or `HITCH_CALL=1` (tests).
  The pet toy crate (the pack's `PetToyCrate`) comes with three of the cats' toys and three of
  the dogs' (the game's `kMedatorCatToyNames` and `kMedatorDogToyNames`: a catnip mouse, a paper,
  yarn, foil or plastic ball; a newspaper, a bone, a hot dog), and looks as full as it is (its
  `empty`, `partiallyFull` and `full` geometry states, full from six). A bored cat or dog goes to
  it and takes a toy of its kind out (`GetToy`, `ac2o_petToyCrate_pickUpToy`...), a cat batting
  it about there, a dog chewing it; a played pet's "Get Toy" sends it, greyed with the game's
  words with none of its kind left in it. Toys lying about are put back by a Sim ("Put Away Toys"
  on the crate: each picked up off the floor and back in it), a Neat Sim of their own accord.
  What's in a crate is kept in saves. `TOYCRATE_TEST=<pet>` with `TOYCRATE_TIDY=1` (tests).
  The wall dancer (the pack's `CatToyWallDancer`, a bird or a feather on a spring hung on a
  wall): a bored cat stands up at it and bats it about (`Play`, `CatWallToyPlay`: the cat's half
  of the pack's clips, rounds of them at random, the toy bobbing and swinging with its own,
  `o_wallDancerToy`; Fun 30 an hour); a played cat's "Play" sends it. A Sim plays with a cat at
  it ("Play With... ›" one of the household's cats that doesn't dislike them, the game's
  `kMiniumRequiredLtr`): the cat's called over before it, the Sim sits to the nearer side (the
  left side's clips mirrored, a child's and a teen's their own), and they play it together for
  half an hour (`catwalltoyplaywith`: its start, rounds, its end), both having fun and company
  (`RunPlayWith`: Fun 60, Social 40 an hour) and the cat liking them the better for it
  (`kLtrGain` 20). `WALLDANCER_TEST=<cat>`, with `WALLDANCER_WITH=1` (tests).
  Cats and little dogs are picked up ("Pick Up", the pack's `PickUpPet`; a cat, a kitten, a
  little dog or a puppy, by a child too): the Sim stoops and lifts it into their arms
  (`a2ac_pickUp_start` and the rest by Sim and pet, a child's `c2â€¦` their own), walks about with
  it held (`_pickUp_pose`, the pet idling in their arms and now and then meowing or barking),
  pets it there ("Pet", `_petHeld`: Loved, and it likes them a little better) and puts it down
  again ("Put Down", `_pickUp_stop`). Anything else that needs their hands has them put it
  down first (the posture's standing transition), and a pet that badly needs something is put
  down for it. `PETCARRY_TEST=<pet>` (tests).
  Cats and little dogs sit in laps (the pack's `SitOnSim`): one short of company goes up to one
  of the family sitting on a sofa or loveseat, jumps up into their lap and is petted there
  (`SitOnLap`: `ac2a_sofa_jumpUpLap`, rounds of `LapIdle`, `jumpDownLap`; a child's `ac2c_`) for
  half an hour to an hour (`kTimeRangeToSit`), the Sim staying put till it's down, both having
  company and fun, and the pet liking them the better every quarter hour (`kLTRIncrease`); a
  lazy or independent pet does it less, a friendly one more (the game's score multipliers). A
  Sim who dislikes it (liking -10, or 0 and Mean-Spirited or Grumpy) won't have it, and it likes
  them the less (`kLTRDecrease`). A played pet's "Sit on <Sim>". `LAP_TEST=<pet>` (tests).
  Horses are fed produce by hand ("Feed Produce ›", the pack's `FeedHarvestable`): what a Sim
  carries that the game's ingredients say horses eat off the ground (`PetSpeciesThatCanEatOffGround`:
  apples, carrots, lettuce, grapes, horse granola...) is held out and eaten from their hand
  (`a2ah_feedHarvestable`), the horse's hunger filling (`kHungerDelta` 10, a carrot a fifth again,
  `kEatingCarrotMod`) and its liking for them up; not while it's ridden or tied. A horse begs a
  Sim for a treat ("Beg For Carrots", `BegForHarvestable`). `TREATS_TEST=<horse>` (tests).
  Pets get at the garden (the pack's `EatFromHarvestPlantPet`): a hungry horse or dog eats
  produce ready on a low or medium plant where the ingredient says its kind eats it off the plant
  (`PetSpeciesThatCanEatOffPlant`: horses most vegetables and fruit, dogs tomatoes and grapes),
  and a horse eats a young plant whole, leaving its shreds (`HarvestableShreds`: gone in two days,
  `kDecayTime`, or cleaned up sooner, "Clean Up"). It takes ten minutes (`kEatTime`, the pack's
  `harvestable_vine_eat` clips) and fills its hunger; a Piggy pet does it the more, a Neat one never
  of its own accord. `GARDEN_TEST=<pet>`, with `GARDEN_WHOLE=1` a young lettuce (tests).
  Pets take to Sims, as the pack's socials (`SocialData_EP5`) have it: each pet has its liking
  for each Sim (its family 30 to begin with, a stranger nothing), warmed by petting, praise, a
  hug, a smoochie, a treat, a horse's neck rubbed or calmed down, cooled by a scolding, more
  for an Animal Lover or a Cat, Dog or Horse Person; the pack's names and the liking each asks
  (a Hug from 20, a Smoochie from 40, Pet from 10), and a pet that dislikes someone turns them
  down with the pack's rejection clips. Pets are on the Relationships panel after the Sims they
  know, with their liking, its state and the household's own marked; kept in saves.
  Pets have the pack's traits: the premade pets their own (the Lionhearts' Muffin is Skittish,
  Noisy and Friendly), an adopted or stray one three drawn for its species (two for the young;
  never two opposites, as the trait table's), shown by their names on the skewer's tooltip and
  kept in saves. They do as the game's `TraitTuning` has them: a Lazy pet tires a quarter
  faster and a Hyper one a quarter slower (and sleeps 15% better), a Piggy one hungers a
  quarter faster, an Independent one misses company a quarter less, a Shy or Independent one
  gets more out of Sims' attention, a Friendly one takes to Sims 15% faster; Neat and Proud
  cats won't use a dirty litter box four times in five and a Piggy one any (kicking its litter
  about), a Skittish cat's startled off it half the time, a Genius pet goes indoors a quarter
  as often, a Proud cat grooms itself from half clean; Lazy dogs, Playful cats, Aggressive and
  Piggy pets eat from the bowl in the pack's own ways (`GetEatingStylesForSim`), and Aggressive
  and Skittish pets turn Sims down with the pack's aggressive and cowering rejections.
  Horses are ridden (the horse's menu's "Ride", for teens and up it doesn't dislike too much: the
  pack's tuned `kMinLtrForMountAvailability`, and it lets them up from `kMinLtrForMountAccept`, -10): the Sim
  goes round to its left side, where the game's mounting jig stands them, saddles it first if
  it isn't (the pack's swipe, its English saddle and bridle put on in their own colours, skinned
  to it and left on after: "Unsaddle" on its menu takes them off; kept in saves), and climbs up with the
  pack's clips, the horse's half and the rider's together (near failing at it three times in ten at
  first, with a swing once skilled: `kNearFailMountChance`, `kSkilledMountChance`). Up there the rider sits
  the horse's every move in the pack's rider clips, in step with its own: its idles (each horse
  idle's rider's half, as `GetRiderAnimationName`; the mounted idles, a pat on the neck, the
  bridle adjusted; at its gaits unsteadily below Riding 5, `kLevelForStableRider`, the pack's
  `_unsteady` halves), and "Ride Here" on the ground takes them there at a walk, or a way off at a
  canter (Riding 1) and a gallop (Riding 2), the horse going at its clips' own pace, a horse good
  at Racing at a faster gallop (from 4, `kLevelForGallopFasterSpeed`, the pack's `ah_run_speed2`
  and its rider's half in step with it) and the fastest at 10. Riding teaches Riding (a point a
  minute, twenty more at a gallop: `kSimRidingSkillGainWhileGalloping`) and the horse Racing at a
  gallop (`kHorseRacingSkillGainWhileGalloping`, tiring it for learning as its Racing has it,
  `kFatigueDecayPerLevel`; on its tooltip, kept in saves); every ten minutes, as
  `BeingRiddenPosture`'s tuning has it, the two grow fonder, the horse's exercise and company and
  the rider's fun and company are seen to, and the rider learns Riding; "Dismount" (or the ride cancelled, or anything
  else asked of the rider) brings them down beside it. `RIDE_TEST=<horse>[:<dx>,<dz>[,<s>]]`,
  A horse in a foul mood throws its rider as its mood turns (at -30 or worse, one time in five; a
  Mean one, ornery, from 25 and two times in five; never a Gentle one: `BeingRiddenPosture`'s
  tuning), and a starving or exhausted one, the game warning of it as they get up, a quarter of
  an hour or so after (`kDistressThrowRiderDelay`): it rears, the rider tumbling off behind it
  with the pack's `throwRider` clips (a teen's own), liking fifty less and Forcibly Dismounted.
  Long in the saddle (three hours untrained to eighteen a master: `kMinSaddleSoreTime`,
  `kMaxSaddleSoreTime`) the rider's Saddle Sore, rubbing their backside (the moodlet's idle).
  `RIDE_SKILL=<level>`, `HORSE_RACING=<level>`, `RIDE_THROW=1` (tests).
  Horses go over the pack's jumps (the gate, wall and scary wall, the oxer and triple bars, the
  water jumps, the fire jumps, the cavaletti trainer), each with its own tuning from the game's
  data (`kJumpTuning`; an oxer's and triple bars' as they stand high). A rider up on a horse picks
  "Jump" ("Practice Jumping" over a cavaletti; greyed on foot, "You must be riding a horse to do
  this", or with the horse in need of a break): the horse is ridden round to a run-up behind the
  nearer start (the jump's `StartSlots`, every jump but a cavaletti both ways, somewhere to land),
  gallops in and goes over with the pack's `HorseJumps` clips, the horse's, the rider's and the
  obstacle's together, carried over by its clip's `world_offset`. How it goes is the game's roll
  (`DoJump`): a chance of clearing it clean and of scraping over by the horse's Jumping (the
  obstacle's `HighSuccessChances` and `LowSuccessChances`), lifted by the rider's Riding
  (`RideSkillModifier`) and the pair's mood (`MoodModifier`), weighed down for a horse that hates
  jumping (`HatesJumpingModifier`); else it refuses at the bars. A scrape knocks a gate's, wall's
  or scary wall's bars down (its half, `knockDown`, left lying) or an oxer's or triple bars' rails
  (`o_jump_down_pose`), till a Sim sets them back up ("Pick Up", "Replace All Rails": the swipe of
  a hand), and a knocked-down jump is ridden straight through (`RideThrough`); a water jump scraped
  over soaks its rider. Going over gives the horse Jumping (`HighSuccessGain`, `LowSuccessGain`,
  more the better its rider rides: `JumpingSkillMultiplier`, up to 1.75) and the rider Riding
  (`RiderHighSuccessGain`); each jump tires a horse for learning (`PetSkillFatigue`, by its
  level's `FatigueModifiers`; never after a hundred and fifty jumps, Tireless Leaper) till it needs a break,
  fresh again over four hours; its Jumping is on its tooltip and kept in saves. The household's
  horses go over the lot's jumps of their own accord when bored or restless (`Jump`: Fun,
  `HorseExercise`), and one that hates jumping kicks a jump's bars down instead (`KickDown`: the
  pack's kick, the bars falling with its half). `JUMP_TEST=<horse>[:<jumps>]`, `JUMP_OBSTACLE`,
  `JUMP_AT`, `JUMP_SKILL`, `JUMP_FORCE`, `JUMP_AUTO`, `JUMP_HATES`, `JUMP_PICKUP`, `JUMP_PIE`
  (tests).
  Horses train for racing at the Dashing Training Posts (the pack's `TrainingPosts`): at a gallop
  through each post on the lot in turn (up to twelve, `kMaxPostCount`), in at one end and out at
  the other (its routing slots, 2.5 m further out: `RoutingSlotPos`), the nearest next, swinging
  out and round to come back through where it would turn back on itself; lap after lap till it
  needs a break from learning or is called away. A played horse is sent ("Train For Racing ›", in
  a tone; greyed in need of a break or with the posts taken, "Shadow is already training on this
  post."), and a restless one goes of its own accord. A rider up on a horse rides it ("Train
  Freebird For Racing", from Riding 2, `kLevelForTrainForRacing`, else greyed with the game's
  words), its tone picked from the interaction queue's tones box, as work's is. The tones are the
  game's XML tuning: Basic Training; Jockey Training (Racing 2, ridden only: Riding 1.5 times,
  Racing 0.6); Endurance Training (Racing 4: at a trot, half as tiring and thirsty, slower to
  learn); Hard Gallop (Racing 6: Racing 2.25 times, twice as tiring and thirsty); Perfect Pace
  (Racing 8: Racing 1.75 times, a little more tiring), each with its words on the box's tips. At a
  gallop the horse learns Racing as galloping teaches it (`kHorseRacingSkillGainWhileGalloping`,
  20 a minute ridden, 10 alone) and the training's own (`SkillRacing`, the rider's
  `RacingSkillMultiplier` on it, a Lazy horse's 0.6, a Fast one's 1.5), exercised and thirstier
  for it (Racing's `kThirstMultiplierPerLevel`), tiring as it learns (no rest from that while
  ridden or training); its rider has fun and learns Riding. From Racing 5 a session leaves it a
  Pumped Pony (+30, two hours: `kLevelForPumpedPony`). Sims about "Watch" (4 to 6 m off to the
  side, `kMinWatchDistance`), turned to the posts, cheering as the horse comes through one
  (`ProdWatchers`), with fun and company (Fun 30, Social 50 an hour), till it's done.
  `TRAINING_TEST=<horse>` with `TRAINING_RIDE=1`, `TRAINING_TONE`, `TRAINING_POSTS`,
  `TRAINING_FRESH`, `TRAINING_WATCH=<first name>`, `HORSE_RACING` (tests).
  The Equestrian Center holds competitions as the game's `EnterEquestrianCompetition` has them:
  a Sim up on a horse picks "Enter Equestrian Competition..." on the center's menu (clicking it
  on foot or ridden up to), then Racing, Show Jumping or Cross-Country and its level (Beginner,
  Advanced, International), each greyed with the game's words for why not: no horse ("You need
  to bring a horse to compete!"), no competition on (every evening from six, Sunday's matinee
  from noon) or entries closed (two hours before the end), the rider's Riding below the
  competition's (`kLevelForEnter…Competition`: 2, 3, 6) or the horse's Racing or Jumping below
  the level's (`kLevelFor…Comps`: 0, 3, 7). The rider rides off the lot's edge to it, the two
  away a hundred minutes inside (ten to start, its eighty, ten after), announced in the game's
  words for it under one of its names (the Southland Stakes, the Moore Horse Show...). Through
  it the game's own competition panel (`HudCompetitionPanel`) shows its name and level, how far
  along it is, the rider's picture, the pace to pick ("Steady Pace", "Take Risks", "Go for
  Broke", each with its words) and the standings of its twelve, the rider's row lit, the others
  shuffling past in a race (`RaceShuffle`). A leg every five minutes scores as the game's does
  from the center's data (`EquestrianCenter`'s `SkillValues`): the rider's Riding's bonus, the
  horse's Racing's and Jumping's for the competition (half each at Cross-Country), the pace's
  chance at a bonus or a penalty (`kToneSuccessChance`, lifted by the rider's Riding:
  `RidingSkillToneMultiplier`), the horse's traits (Fast and Lazy at racing, Agile and Hates
  Jumping at jumping: `kPetTraitBonus`, the horse's own rather than, as the game's code slips,
  the rider's), and the two's mood (`kMoodScoreMultiplier`); the place is the best whose score
  it reaches on the center's `Scoring` table (a racer's projected over the race as it goes),
  with its prize. The rider's hunger, bladder, fun and company and the horse's needs hold
  meanwhile. At the end, the game's words for a poor finish, a placing or a victory, the prize,
  Riding for the rider and Racing and Jumping for the horse (`kSkillPointsAdded`, not for one
  needing a break), and a winner's trophy (the NATHCR Championship Trophy, the Lepping Classic
  Trophy, the J. Black Cross-Country Cup) in the rider's inventory; they ride home after. The
  center's map tag says when its next competition is, or that one's on. A horse is sold there
  too ("Sell Horse", greyed on foot as the game's is: "...needs to ride or lead a horse into the
  Equestrian Center to sell it"): ridden in, the game asks if they're sure at its price
  (`HorseManager.GetHorseCost` with its tuning: six hundred a level of Racing and of Jumping, two
  hundred for each good trait and a hundred off a bad one, four to six hundred besides), and
  sold, the price is the household's with the game's words for it by how much, and the rider
  comes home on foot. And horses are bought there ("Buy Horse", greyed where the household has
  no room for another pet): inside, the game's own Buy Horse dialog (`HUDBuyHorseDialog`) shows
  the center's horses for sale (its `BuySellHorse` pool, four to eight topped up each day: grown
  horses of the breeds Create a Pet lists, two to four traits each with the agile, fast and
  genius ones half as likely again, as `EquestrainHorseCreator` draws them), each its breed's
  picture and its name (`HudPetAdoptionEntry`) and, pointed at, its breed, traits and price (the
  game's for a horse bought, a fifth over its worth). Picked (Accept greyed with the game's words
  where the household can't afford it), the game asks if they're sure at its price, then for its
  name ("Name Your Horse"), and the horse comes home with them, fonder of its buyer
  (`kRelationshipBoostOnBuy`). `COMPETE_TEST=<horse>:<kind>:<level>`, `COMPETE_SKILL`,
  `COMPETE_PACE`, `COMPETE_PIE`, `COMPETE_SELL`, `BUY_HORSE_TEST` (tests).
  The pack's longer socials are played in their parts, start, loops and end, the pet's half of
  each in step with the Sim's: Rub Belly (a dog liking them from 40, rolling over between them),
  Play (dogs), Brush (cats and dogs; Brush Horse), the Sim with the pack's pet brush in hand and
  the pet's hygiene seen to as it's brushed; and Play Fetch (dogs, as the pack's `PlayFetchJig`):
  the pack's stick readied, thrown and run after, brought back in the dog's mouth and handed
  over, or a throw faked, round and round, the stick passed between the Sim's hand and the dog's
  mouth as the clips' parent events have it; and Tug of War (dogs and puppies, as the pack's
  `TugOfWar`): the pack's toy rope dangled from the Sim's hand on its own rig, swinging as its
  clip moves it, until the dog lunges and takes hold, then the rope between the dog's mouth and
  the Sim's hand, drawn out to reach it as the game's IK does, as the two pull back and forth; the
  clips' visibility events swap the dangling rope for the held one and back. Fun for both, and
  tiring for the dog (`kTugOfWarEnergyCommodityUpdate`). `PET_YAW`, `PET_PITCH` with `PET_CAM`
  (tests). Talk To Pet (any pet, the game's `TalkToPet`): the Sim's `talkToPets` reaction for the
  pet's size, low for a cat or little dog, medium for a dog, high for a horse, the pet sitting (a
  horse standing) to listen. Whisper To (horses and foals): the pack's start, loop and end, both
  sides. Clean Hooves (grown horses): the pack's clip with its hoof pick in hand, the horse lifting
  each hoof in turn, cleaner for it.
  Pets seek company of their own accord, as the pack's autonomous socials have them: one short of
  company or fun goes to one of the family standing free, or another of the household's pets, and
  greets them the pack's way, each playing its side of the pack's clip turned to the other: a dog
  licks a Sim it likes, a cat rubs round their legs (Mark Sim), a horse nuzzles them; one it
  hardly knows it sniffs; and one that dislikes them a dog pees on, a cat scratches, a horse bites
  at. Pets nuzzle and sniff each other, and cats and dogs short of fun play together
  (`PlayPetToPet`: its start, then rounds of play and swapping who chases). A Sim busy at
  something is waited for; company and fun for the pet, company for the other, and the pet's
  liking up a little, or down for a mean one. A dog fond of a Sim barks for joy now and then
  (`barkAt_positive`); one that dislikes them may growl instead, the Sim scolding it
  (`growlAt_scold`), and a cat hiss (`HissAt_recoil`). Cats and horses groom their own kind
  (`socialGroom`: its start, rounds and end, both sides), and bored cats pounce on each other in
  play (`soc_pounce`). `PET_GREET=<pet>[:<whom>]`, `PET_GREET_HOW=<greeting>` (tests).
  Dogs learn tricks (the pack's `TrickSkill`): "Teach Trick..." on a household dog's menu (for
  teens and up) offers each trick its Tricks level allows (Sit, Sit Up, Speak, Shake, Roll Over,
  Play Dead, from the tuning's `kTrickSkillLevelRequired` 0 to 5), and teaching goes round the
  pack's `DogTricks` clips, both sides together: the trick shown, the dog trying it (getting it
  more often the further along it is: `IsPracticeTrySuccessfull`) or not, again; each minute is
  practice (more for a happy dog that likes its teacher, a Genius dog, a Dog Person teaching,
  less for a Clueless one, the tuning's bonuses) till it has the trick (150 to 600 points, by
  trick: "Buckley learned to Sit!"). The dog gains the Tricks skill as it goes (by the skill's
  own five levels) and tires of learning (the pack's `PetSkillFatigue`: four hours, half as fast
  again for a Lazy dog, three quarters for a Hyper one), needing a break before it learns more.
  "Tricks..." asks it for one it knows. Both make them fonder of each other; the dog's tricks are
  on its skewer tooltip and kept in saves. `TRICKS_TEST=<dog>:<n>[:command]`, `TRICKS_KNOWN=<n>`
  (tests).
  Minor pets, the pack's (its `MinorPets` table, baked: 46 turtles, snakes, lizards, rodents
  and birds with their names, descriptions, rarity and worth): a turtle, snake, lizard or rodent
  terrarium is stocked from its menu ("Stock ›", the stockable species of its kind at their
  most, the game's `StockCost`), the species' own model in the terrarium's slot for it. It
  hungers and eats from its dish a serving at a time (four, "Fill {pet}'s Food (§50)", in
  proportion when part full, greyed when full or unaffordable, as the game's `FillCost`); unfed
  two days it dies, and of old age after two to ten days and one to three more. The terrarium
  gets dirtier every twelve hours it's lived in ("Clean {pet}'s Terrarium", with the pack's
  clips); "Watch {pet}" is fun (the pack's watching clips), "Show {pet} Info" tells its
  kind, rarity, worth and how it's doing, and a dead one is mourned and laid to rest. Kept in
  saves. A bird cage (the pack's `BirdCage`) is the same for a bird, with its own clips:
  stocked with one of the pack's stockable small or large birds, fed, watched, cleaned. A large
  bird is taught to talk (`Teach To Talk`, ten minutes a lesson, one of the ways it hasn't
  learned: Happy, Greetings, Love, Angry, Scared or Songs; the pack's half a point a minute,
  two for songs, a quarter more for each level of the Sim's Charisma; not when it's hungry), and
  once it can say something it's talked with (`Talk With {bird}`): a Charisma point each time,
  and company, more the more it can say. What it knows is on its info and kept in saves.
  `TERRARIUM_TEST=1` with `--place terrarium` (or `birdcage`; `TERRARIUM_SPECIES=<species>`,
  `TERRARIUM_TEACH=<way>`) (tests).
  `PET_NEEDS=hungry|bladder|tired` and `PET_BOWL=1` (tests).
- **Supernaturals**, from the Supernatural pack (and Late Night's vampires): vampires,
  werewolves, witches, fairies and zombies, chosen in Create a Sim's Life State row and kept in
  saves. Moonlight Falls' Sims come as the world's own table has them (its `CharacterImport`'s
  `SupernaturalData`: the Wolffs and Gandillons werewolves, the Snypes and VanGoulds vampires, the
  MacDuffs and Crumplebottoms witches, the Goodfellows and Summerdreams fairies, townies too).
  Vampires are pale
  with red eyes, drink plasma juice from the fridge rather than eat, dash when they run and
  feel the daytime sun (Too Much Sun) out of doors; zombies are grey-green and shamble and
  groan. The moon waxes and wanes over the game's eight-day lunar cycle (shown on the clock),
  and under the full moon werewolves turn, with the pack's transformation, into their wolf
  form (its shaggy hair and beard, darker and furrier, amber-eyed, prowling and sniffing about)
  and howl at it, turning back at dawn. Fairies wear the game's glowing wings on their backs,
  fluttering. Each kind has its own socials, with the pack's animations: a vampire's hypnotic
  gaze and talk of plasma, fairies' frolics, tricks and bragging about their wings, werewolves'
  sparring, and witches' charms and curses cast with the wand.
- **Water effects**: fountains gush and fill their basins, showers spray from the head and taps
  run while someone's at them, each from the object's own effect slot (the game's RSLT slots).
  TVs show a programme on the screen (at the TV's screen slot) while anyone's watching, its
  light flickering on the room. Fountain jets (the game's `FountainJet`s, set in a fountain
  built with the Fountain tool or a pond) play as their kind does, their water in streams landing
  in the circle their model marks out: a geyser straight up, a dome in sixteen arcs all round, a
  dual dome with a taller tier inside, a spray in one arc ahead; the circle itself (the game's
  grab area, `SetGrabbableVisibility`) shows only in Buy and Build mode, and the jet stands where
  its nozzle is, not across its whole circle. Fountains and fountain jets are heard, their own
  loops louder the nearer the camera (a jet's by its instance name, as the game's
  `Sound(ObjectInstanceName)`; a fountain's running water by its style: the French, the Asian,
  the lounge's, the science one's, the Aztec, the future's). A fountain can be *View*ed (the
  game's `ViewObjects`: Fun, from a metre and a half off its rim, any side, as its
  `MinDistanceToView` has it), the watcher looking it over and then liking it, loving it or
  shrugging, theirs for that fountain (`--place fountain --use Fountain`, tests). The game's stings and interface
  sounds the scripts name (a pet's pregnancy and litter, the Equestrian Center's finishes, the
  holidays', the queue's click...) and Create a Sim's voice lines are baked with the rest.
  Machines are heard as their scripts start them: a washing machine or dryer running (its
  `washer_running_loop`/`dryer_running_loop`, cheap or expensive) and its buzzer when the load's
  done, a computer in use (`comp_run_cheap_lp`, `comp_run_exp_lp`, a laptop's
  `comp_ltop_run_lp`), a fire in the hearth (`fireplace_fire_small_lp`, a raging one's large). `LAUNDRY=<n>`, so many clothes waiting (tests).
- **Lots' own ground**: lots keep their sculpted ground; its dips are carved back into the
  flattened world (Central Park's sunken plaza with the fountain basin set into it, hollows on
  the beaches), and ground-level paving follows the ground.
- **Cooking dinner**: the cook first fetches the ingredients from the fridge (its door swinging
  open and shut), carries the tray to the nearest counter and chops them there, then takes the
  frying pan to the stove, each with the game's animations and props; the meal cooked, the
  platter is carried to the nearest counter or table and set down, and dinner is served. Where
  the recipe allows (the game's `Allows_Food_Processor`: spaghetti, mac and cheese, pancakes,
  cobbler, chili...) and there's a food processor on the counter, the tray's taken to it instead
  and its ingredients whizzed up (`FoodTray_Prepare.BringTrayToFoodProcessor`: the lid off, the
  tray tipped in, a wait while it runs, the mix poured out, the processor's own half of each
  clip), quicker than chopping.
- **Television**: *Watch TV* turns the set on, then the Sim sits down on a sofa or chair facing
  it to watch (the game's seated and armchair TV animations; standing when there's no seat), the
  screen flickering with pictures as long as someone watches.
- **Sofas seat two**: a loveseat a cushion each, a three-seater its middle and the next, so a
  second Sim sits down beside the first (to watch the TV, read, or just sit), walking up to the
  cushion that'll be theirs, and the two can talk where they sit; a nap along it wants it to
  themselves.
- **TV channels**: *Change to...* lists the channels the set gets, as the game's TV table has
  them: a cheap set the first four (Action World, Sports Universe, Romantic Rendezvous, KidZ
  Zone), a moderate one Cookin' Cable, Terror TV and Got Garden? as well, an expensive one Halls
  of History and Fishing Fracas, the best the Super Shopping Network too. A Sim turning it on
  puts on the channel their traits like (sports for the athletic, gardening for a green thumb),
  which is more fun to them; Cookin' Cable teaches Cooking (and now and then a recipe), Got
  Garden? Gardening and Fishing Fracas Fishing; Terror TV frightens neurotic, cowardly and
  over-emotional Sims off it. *Work Out* puts Fit Net on: jumping jacks, knee bends and side
  stretches in front of the set (the game's animations) for Athletic skill. A set can be turned
  on and left on, or off again, there and then (the game's `TurnOnTV`, `TurnOffTV`). A stereo
  has *Cardio Exercise* and, for teens and up, *Strength Training* (the game's
  `AthleticGameObject.WorkOut` there), the same exercises with it put on the game's workout
  station, Electronica. Turned on, its volume's changed (*Change Volume... ›* Low, Medium or
  High: the game's gains, a quarter, three fifths and full) and a song skipped there and then
  (*Skip... ›* Forward to another, Backward to the one before), as its `ChangeVolume` and
  `SkipSong` are.
- **Reading**: *Read a Book* at a bookshelf takes a book down (the game's animation), carries it
  to the nearest free sofa or chair and reads it sitting there, turning the pages (standing at
  the shelf when there's no seat free). The morning paper is picked up off the ground and carried
  to a seat to be read the same way (or read standing where it lay).
- **Fireplaces**: Sims light a fire with the game's animations; it burns a few hours, flames
  dancing in the hearth and a flickering warm light on the room, and they warm their hands by
  it or put it out. Now and then a spark catches the floor in front. Candles are lit and blown
  out too: a little flame and a soft flickering light for a few hours. Anyone within ten metres
  of a fire is Cozy (the game's `CozyFireBuffNormal`, 10); *Poke Fire* (the game's poker clips,
  fifteen minutes) sets it raging for twenty, brighter, and Cozy 20. A Daredevil teen or older
  will *Play with Fire* while it's lit, by choice or of their own accord (the game's
  `PlayWithFire`: hands in and out of the flames, fun 50 an hour), and past its first five
  minutes, every two a chance in ten (the Clumsy's a quarter more: the fireplaces' tuned
  `ChanceBurnSelfWhenPlaying`, `kClumsyTraitChanceBurnSelfOnFireplace`) of being burned: fun 15
  less and the game's burnt ending, hands shaken and blown on. A Handiness 9 Sim can make the
  Upgrade: Change Fire Color (knelt at the hearth with the game's upgrade clips, as for its other
  upgrades), and then a lit fire's *Change Fire Color ›* menu turns it Blue, Green or Purple, or
  back to Normal (any but the one it is: `ChangeFireColor`, a pinch thrown in), flames and light
  in the colour (the tuning's `...FlameLightChannel`s), kept for the next fire and in saves.
  Warming hands has its ending too. `FIRE_TEST=play|color:<colour>|menu|upgrade`, `FIRE_BURN=1`,
  `FIRE_YAW`, `FIRE_DIST` (tests). Build mode sells the
  fireplaces at their prices (the game has them out of the Buy catalogue, so they were missing
  from the Construction catalogue's Fireplaces tab), and a chimney built up over one is just a
  chimney: nobody tries to light it.
- **Homework**: children and teens come home from school (Monday to Friday) with homework,
   and sit down at a table to do it (the game's homework animations and base completion rate;
   faster for Bookworms, Workaholics and Multi-Taskers, slower for Perfectionists); done, it
   lifts their grades; left undone, it drags them down. Its pace is the game's tuned
   `GetCompletionRate`: quicker in a good mood (Happy, Very Happy, Elated), with another
   student at theirs within ten metres, at the library or when failing, and a teen's a third
   harder (`kTeenDifficultyMultiplier`). A student can *Copy Bella's Homework* from another of the
   same school further along with theirs (the game's `CopyHomework`: three times the pace, and
   Fight the Power when it's done); seen at it by the one whose homework it is (within five
   metres, the game's broadcaster), they're shooed off (a child's shoo, a teen's insult) and the
   copying's over. `HOMEWORK=<name>[:<percent>],...`, `COPY_TEST=<name>`, `COPY_CAUGHT=1`,
   `MENU_OF=Homework` (tests). A teen or grown-up
  can Help with Homework (a Friendly social, offered while there's homework): it's done, with
  better grades, the helper learns a little Logic, and the hours count towards Teacher
   Extraordinaire (whose teachers get through it twice as fast). A grown-up can tell a child or
   teen with homework to "Do Homework" (the game's own social, which family-minded parents use
   unasked): one of the household, or who likes them well enough, sets about it there and then.
   Grades and unfinished homework
   survive saves, including partial homework progress and school visits in progress;
   cancelled homework can be resumed, with its percentage shown in the school tooltip.
   Becoming a young adult clears school
   grades and remaining homework.
- **Dates**: Sims ask each other on dates; for a few hours the date keeps them company
  (flirting, chatting, complimenting), and it ends a Great Date or a Bad Date (the game's
  moodlets) by how much closer they've grown and how they feel.
- **Babysitter**: when the grown-ups and teens are all out and a baby or toddler would be home
  alone, a babysitter arrives by car, feeds them, changes them and plays with them, and goes
  home (paid §10 an hour) once someone's back. Visitors don't sleep in the family's beds or
  use its shower.
- **Families**: who is whose parent, from the town's premade families and the household's
  births and adoptions (kept in saves). The Relationships panel names family ("Son · Good
  Friend", "Grandmother", "Cousin") and partners as the game does (Wife, Boyfriend, Fiancée),
  and relatives, out to cousins, can't romance one another. The Simology panel's Family Tree
  button puts up the game's own family tree dialog: the Sim's grandparents and parents above
  (each couple over their child), brothers and sisters beside them and their spouse at their
  side, children and grandchildren below, in the game's thumbs with their portraits and the
  game's connecting lines, the ellipsis on those with more family out of view; a click on
  anyone puts them at the middle.
- **Maid**: hired by phone (§15 an hour, kept in saves), she comes every morning at nine in the
  game's maid service car and French maid's uniform, clears away the dirty dishes and spoiled
  food, empties the trash cans and goes. The service Sims wear the game's own uniforms (never
  worn by anyone else) and aren't kept in saves.
- **Moving house**: the phone's "Move to a New Home" saves the game and opens the lot chooser;
  on the chosen lot the household starts afresh with everything else they had (Sims, skills,
  jobs, relationships, money, wishes, garden seeds, collection, the town's story), the old
  home's bought furniture sold back for four-fifths of its price.
- **Moving out**: the phone's "Move Out ›" sends a grown-up of the household (or a couple of
  them) off to a home of their own, as the game's move splits a household: they take its share
  of the money (a tenth for each who goes, at least §1,000, as `GameEntryMovingModel` has it),
  choose and buy their home in the play flow with that, and are a household of their own after,
  living their lives about town and playable with Change Household. The rest stay on where they
  are; who's married to whom and who's friends with whom carries on between them. Someone has
  to stay behind with any children.
- **Changing household**: the game menu's "Change Household" lists the town's other families
  (each with who's in it, their money and their home): the households played before, then
  the world's families never played. The household being played stays in town just as it is,
  kept in the save to come back to, and the one chosen takes over at the same time, in the
  same town, with the town's story and family tree as they stand. A household played before
  picks up where it was left; a town family moves into their own home. Who knew whom goes
  across both ways, and the families played before are about town while another is played
  (the town's story leaves them as they were); their homes stand as they left them, with the
  walls and floors they built and painted and the furniture they bought (and not what they
  sold). Changing doesn't save the game by itself.
- **Edit Town** (game menu): the town from above with every lot outlined (your home gold,
  homes green, empty homes white, community lots blue) and a list of every lot with who lives
  there. Pick a lot to play its household, or evict them to the household bin (a household
  played before has its furniture sold for four-fifths of its price; the house stands); pick
  an empty home to move a family from the bin into it. A house no one lives in can be
  bulldozed (the lot left empty, to move onto and build on), an empty lot can have any of the
  town's houses on lots its size put down on it (furnished as it stands, roof and all), and a
  lot no one lives in (without a career's rabbit hole) can change type: residential, or a
  park, gym, library, pool, art gallery, beach or fishing spot to visit. Where everyone lives,
  and all the town's changes, are kept with the town's story in the save, and the lot chooser (a new game, moving house) won't move anyone
  into a home already lived in.
- **Story progression**: the rest of the town lives on. Each morning the world's other Sims
  grow older (elders passing away in time), single grown-ups pair off and couples marry,
  married couples have babies, and grown-ups find jobs and are promoted. The household hears
  about Sims it knows, the morning paper carries the town's news, and it's all kept in saves:
  the town's Sims come back older (or not at all) when the game is loaded.
- **Social worker**: a baby or toddler left starving for six hours, or a child for twelve
  (warned halfway), brings the social worker by car; she takes the child away and the family
  is heartbroken. She also brings adopted children: the phone's "Adopt a Child ›" (a baby —
  given a crib — a toddler or a child, a girl or a boy), who join the family a couple of hours
  later.
- **Food quality**, as the game cooks: each dish's food points are its recipe level's, 1.5
  more for every time the cook has made it before, the stove's own (nothing on a cheap one, 20
  on the best), 15 for a Natural Cook's or a Perfectionist's touch, three quarters of that for
  a group meal, making it anything from Horrifying to Perfect (a Menu Maven's a quality better):
  "Mia made Nice Sushi for 8". Eaten, it's a Good, Great or Amazing Meal at its strength (10
  for Neutral to 50 for Perfect) for eight hours. Food burns at the game's odds for the cook's
  level against the recipe's (a third of the time for a novice, never for a Natural Cook) and
  the stove's (half again on a cheap one, never on the best); a burnt dinner is served all the
  same, and does nothing for anyone's mood.
- **Fire**: a poor cook can set the stove alight, at the game's odds (the food burnt, and then
  the stove's own chance of catching, from one in a hundred on the best to one in five on a
  cheap one); the flames flicker and light
  the room, spread to what's beside them and ruin it (charred, the model's own Burnt look,
  until it's mended), and Sims nearby panic with the game's
  fire animations. Anyone caught in the flames burns, in flames head to foot, dashing about in
  a panic (the game's on-fire run) between bouts of flailing: they may stop, drop and roll, or die
  (the Grim Reaper comes). A smoke alarm in the burning room goes off for
  ten minutes, heard all over the house, and calls the fire department at once (otherwise someone
  phones a little later), and a firefighter in uniform arrives by fire truck to put out each
  fire with the extinguisher. Once five are burning (the game's `kNumberOfFiresForWatchFire`,
  tuned), the town comes to watch (`FireSource.WatchFire`: anyone within sixty metres, once
  each): a fire out of doors from six metres off, facing it; one in the house from outside the
  front door, or by the mailbox when the door's too near the flames (`RouteToFrontDoorOrMailbox`),
  with the game's watching animations, a child's their own, till it's out. The household's own
  panic instead, and the Daredevils and the Brave don't stand about (`WATCH_FIRES=<n>`,
  `FIRE_WATCH_CAM=1`, `NO_FIRE_DEPT=1`, tests).
- **Ghosts**: the household's dead rise from their tombstones in the small hours, see-through
  and tinted by how they died (pale blue for old age, ember-orange for fire), float about the
  lot with the game's ghost animations and give the living a fright (Scared). The living can
  talk with them as with anyone (every social but moving in, as the game has it for ghosts not
  yet playable): a ghost holds still while it's talked to, turns to whoever's talking, and comes
  to like them back; it's the same ghost that rises night after night, knowing whom it knew, and
  those who know it well aren't frightened by it any more. Graves, who lies in them, and who
  their ghosts know (both ways) are kept in saves. By day a ghost rests in its grave, unseen. A
  tombstone can be picked up there and then ("Pick Up Grave", the game's `Urnstone.PickUpGrave`,
  not while its ghost is out): it goes into the Sim's inventory as an urn, with who lies there,
  how they died, their epitaph and whom they knew; from there it's put down again ("Place
  Grave", on the lot where the player sets it, its ghost rising from it again), or laid to rest
  in the town's mausoleum ("Manage The Dead ›" there, the game's `Mausoleum.ManageDead`: leave
  an urn carried, or take one resting there home). A tombstone stored in the family inventory
  keeps its dead too, and all of it's kept in saves (`GRAVE=1` with `URN_TEST=pick|place|mausoleum`,
  tests). Once in a while the science lab calls someone who was close to the dead (liking 50 or
  more, the game's `kMinRelationshipToRestoreGhost`) with the game's "Oh My Ghost!"
  opportunity: with an urn carried there, "Restore Ghost of …" (`ScienceLab.RestoreGhost`, an
  hour inside) brings the ghost back as one of the household, see-through in the colour of how
  they died, with a mind of their own; once the opportunity's done it costs §3000 the next time
  (`kGhostRestorationCost`), greyed without the money or with the household full
  (`URN_TEST=restore`).
- **Burglars**, as the game's `BurglarSituation` and `PoliceSituation`: some nights a burglar in
  black slips onto the lot, his sting heard and the game back at normal speed, and bags the
  priciest thing in the house. A burglar alarm goes off when he's in its room (or within ten
  metres of it, both out of doors): its light turns red (the model's own `redLightOn` state) and
  flashes, it's heard and wakes everyone within thirty metres, the police are called, and he runs
  to it and panics there for up to forty minutes, then makes off. The household react when he's
  within twenty-five metres: Cowards faint, the Brave (even asleep) run up and fight him, the
  rest run up and panic, and one awake calls the police. An officer in uniform arrives in the
  cruiser, fights him unless he's beaten already, and cuffs him with the game's animation; the
  loot goes back where it was, with a §500 reward if it was one of the household who beat him.
  Should he beat the officer, he's away with it. Anyone he beats leaves him be for the night, and
  the frightened don't run after him once he's making off (`--do Burglar`, `BURGLAR_AFTER=<seconds>`,
  `BURGLAR_CAM=<distance>`, `BURGLAR_FIGHT=win|lose`, `BURGLAR_STEAL=<minutes>`,
  `BURGLAR_POLICE=<minutes>`, tests).
- **Who wins a fight** (any Fight, a burglar's too) is the game's `DecideWinnerOfFight`: a martial
  artist beats anyone who isn't, a Loser loses, a Body Builder wins; else it's even, tipped 8% for
  each level of Athletic between them, 40% by a Brave, Evil or Mean-Spirited fighter, and 25% for
  the police.
- **Traffic**: the game's cars (sedans, hatchbacks, pickups, vans, sports cars) drive the
  town's roads around the camera, keeping right along the world's own road graph and turning
  at its intersections; the school bus, the carpool and taxis pull up at the curb to take Sims
  away and bring them back. A household with a car of its own takes it out on its trips and
  to work, as the game's Sims drive themselves: it leaves the driveway and drives off with
  them, and comes back when they do. Clicked, the car offers what the game's `CarOwnable` does:
  "Go to Work" when it's nearly time, "Go to Community Lot...", "Visit Lot..." (the town's
  families' homes, nearest first), each "...with..." the household's Sims about (Everyone, or
  one of them; they drive over too), and "Go Shopping" to the grocery's Shop while it's open.
- **Bicycles**, as the game's (`Bicycle`): the NostalgiCycle for teens and up and the Bi-Trike
  for Kids, greyed for the wrong age with the game's words ("...is too young to ride
  adult-sized bikes"). A bike offers its car's trips and "Make Preferred Vehicle" (`SetOwner`);
  going out, a Sim takes the vehicle they prefer (or the one whose menu they picked a trip
  from), else the car, else a bike their size (children's own). They go to its side, get on and
  push off with the pack's `bicycle_getOn` (the bike rolling forward as the clip rolls it), and
  ride off the lot to the street, wheels and pedals turning at the riding cycle's pace, Saving
  the Environment as they go (the game's moodlet, +10); the bike's gone till they're back, and
  then they ride in from the street, roll up to where it stood and get off (`getOff`). With a
  bike rack on the lot (the Vertistation Bike Rack, the game's `BikeRack`), a bike ridden home
  is parked in it, in the nearest with room (`TryParkBikeInRack`), else where it stood.
  `BIKE_TEST=1`, `BIKE_RACK=1`, `BIKE_DIST` (tests).
- **Collecting and fishing**: the world builders' spawners leave gems, metals and space rocks
  about the community lots (from the game's own tables, with their odds and prices); Sims
  crouch to collect them, catch the butterflies flitting about by day and the beetles in the
  grass (each kind in its colour, caught with the game's catching animations), and fish at the lots' fishing spots with the game's casting and
  reeling animations, rod in hand, from the shore nearest that they can walk to, catching what
  each spot holds by Fishing skill. A catch weighs what the game's would (heavier with skill
  beyond what the fish needs, and the more of the kind caught), and its weight makes its
  quality, Normal to Perfect, and its price; the journal keeps the heaviest. **Bait**, as the
  game's: produce from the inventory (and fish, live bait, from Fishing level five) on the hook,
  from "Choose Bait..." or as last time ("Fish with Apple (Minnow)", the fish named once its
  bait's known). Each fish likes one bait (the game's table): with it on, that fish bites
  twelve times as often, even beyond the Sim's skill, and runs heavier for better bait; a third
  of catches use a piece up; catching a fish on its bait teaches the Sim that bait. Finds go in
  the finder's inventory, and the Collection Journal (J) is the game's own dialog: its
  statistics, metals, gems, insects and fish tabs, and the game's table of each kind's finds
  (picture and name, greyed until found; rarity; how many the household holds; what one
  fetches). A space rock is only a space rock till it's looked over from the inventory (the
  game's *Analyze Space Rock*, or *Analyze All* of a stack, the rock in a thought balloon): then
  it's one of the game's `RockNames`, a Howardite to a Mesosiderite, worth its multiplier times
  what it was (0.5 to 10), kept apart from the rest, and the game's words say how it came out,
  quite common to astounding (a Gatherer's ten times rosier, as the game's
  `kGathererTraitSpaceRocksAnalyzeBetter`). With half the kinds analyzed a new kind's tried for
  five times over, with all of them one worth two and a half times or more (the Collecting
  skill's rock collector challenges). `ANALYZE_TEST=1|all|menu` (tests).
- **Career celebrities**, as the base game's `Celebrity` has them: a rock star from level 8, a
  symphony player from 9, a sports star from 8 and a politician at 10 (`Career.IsCelebrity`, the
  tuned levels). Anyone child and up within eight metres of one (not of their household, nor a
  friend or sweetheart) may react, eight times in ten at each of the broadcaster's pulses, once
  in two hours: a cheer or a wave, now and then a boo (`kProportionOfSimsThatRespondNegatively`
  0.15). Taken well, they get on a little (friendly 25, liking 3) and most go over: some, if the
  celebrity signs autographs (the musicians and athletes, not the politicians), to ask for one,
  the rest to greet them. Cheered five times in two hours (a boo taking off half), the celebrity
  is a Celebrity (+30, two hours). A fan after an autograph follows them about at a run when
  they get five metres off, excited, then by turns impatient, then only impatient (the game's
  anims, ten to fifty minutes each), the celebrity in their thoughts; the celebrity *Sign
  Autograph*s for them (the game's social and clip, of their own accord when free), or *Deny
  Autograph* turns them down (a shoo), and turned down or kept waiting too long they like them 50
  less, take it as an insult and sulk, cry or boo. `CELEB_TEST=<career>:<level>[:<branch>]`,
  `CELEB_FAN=1`, `CELEB_SIGN=1` (tests).
- **Celebrities** (Late Night), as the game's `CelebrityManager` and `Celebrity` tables have
  them: each Sim's level, Fame Leecher to Superstar, the world's own celebrities as its
  `CharacterImport` says (Bridgeport's twenty: Matthew Hamming and Lola Belle Superstars), kept
  with the town. Points come as a Sim gets closer to a celebrity (a Friend 1,000, a Good Friend 500,
  a Best Friend 1,000, a Romantic Interest 1,100, a Partner 1,750, a Fiancée 2,000, a Spouse 3,000,
  the first time each is reached and scaled by how they stand: twice and a quarter from a nobody
  to a Superstar, nothing from a Superstar to a nobody), from an actor's Take Headshots at work (a
  point a minute), a tenth more for a Film Sim from level 4; 100 to leave level 0, then 1,500,
  2,000, 4,000, 6,000 and 10,000, each level told in the game's words. A celebrity paying at a
  rabbit hole is let in free now and then or given a discount (half to seven tenths of the price,
  likelier the more famous), with the game's words, and Got Recognized; the makers send free stuff
  every 96 hours at level 1 down to every 48 at the top, the level's own objects put in the family
  inventory. The town's celebrities rise and fall with story progression (a Sim high in their
  career or of a household worth §100,000 likelier to rise and less to fall). The Simology panel's
  star opens the game's Celebrity Journal: the level's stars, the bar to the next, and the counts
  (celebrities known, discounts, freebies, money saved); Film's Celebrity Level metric counts it,
  and actors work Take Headshots, directors Work On Script (Writing). `FAME=<level>[:<points>]`,
  `FAME_JOURNAL=1` (tests).
- **Vending machines** (Late Night): *Buy Soda* or *Buy Candy* (the healthy one has both),
  with the game's clips, the coins in and the can or the bar out of the tray, and had there
  and then (a little hunger, as the game's), §5 away from home, free at home. One in ten sticks
  in the machine (a glare at it, and nothing to pay); *Shake Machine* or *Slam Machine* may
  shake it loose, or one for free, or topple the machine onto them, at the game's odds (the
  slam riskier). Catalogue objects
  come in their first swatch, as the game sells them (some, the vending machines, have no
  picture of their own without one).
- **Bars**: *Make a Drink* at any of the catalogue's bars: the Sim pours from the blender,
  blends, serves and sips, with the game's animations and props.
- **Grills, coffee makers and alarm clocks** from the catalogue: a grill's *Grill ›* menu
  cooks the game's grilled recipes the Sim knows (hot dogs, tofu dogs, burgers, veggie
  burgers, grilled salmon, tri-tip) with the barbecue animations and serves them like a
  group meal; a hot-beverage maker brews a cup for energy (and a trip to the bathroom
  later), each Sim's favourite drink by name as the game puts them together ("Drink Double
  Banana Lite Latte with Chocolate Swirl"; the Evil's Evil, the Good's Delicious, the
  Daredevils' Extreme), *Try Something Else... ›* six more, and *Serve Hot Beverages* a tray of
  four cups of whatever it comes up with, set out on the counter beside it with the machine's
  clips (the server has the first), for anyone to take one from (the tray's cups taken away
  one by one; the empty tray's cleaned up as dishes are); a set alarm clock wakes the household's workers an hour before their shift and
  the schoolchildren an hour before the bus, and stays set in saves.
- **Fire pits, picnics, toys and the rest of the catalogue**: a fire pit is lit with the
  lighter (flames in its bowl, a glow on the ground about it), hands are warmed by it and
  marshmallows roasted on the skewer and eaten off it, and it's put out with the poker; a
  picnic basket gives a picnic on the ground off paper plates; a picnic table seats four on
  its benches (the game's four places, getting in and out with its own animations), sat at or
  eaten at like a dining table; a buffet table serves a plate
  of food; children bake pretend cakes in the toy oven, bowl and spoon in hand; men and boys
  use the urinal (whistling); recycling bins take the trash; a bath can be a bubble bath
  (with bubble bath in the house) or a play with the rubber duck (with one about); a
  football or baseball about lets two Sims *Play Catch* a few metres apart, throwing it soft,
  hard, wimpy or showing off; and a house phone on the wall or a table opens the phone's
  menu. All with the game's own animations and props.
- **Play Tag**, as the game's "Play Tag" social and its `PlayTagSituation`: a child, or a
  Childish teen or older (`TestPlayTag`), asks anyone from childhood up under Friendly, and
  children do it of their own accord (the outdoorsy and the Childish keener, never one who
  hates the outdoors), tagging them with the game's `Tagger`/`Taggee` clips. Taken up, the one
  who asked is "it": the other runs off outdoors on the lot, six to ten metres at a time and no
  further than forty from where it began (`kMaxDistanceFromOrigin`), laughing as they go
  (`vo_playtag_runA`, a child's `runC`); after a run they may stop to catch their breath
  (`loopBreathe`: the heavier and less fit the likelier, at least three times in ten), and a
  moment after they've set off (`kHunterDelay`) "it" runs after them to where they ran.
  Caught out of breath within three metres, they're tagged (`Tagger_accept`), and once they've
  their breath back they're "it". It's fun (50 an hour) and social (100), and they get on
  (friendly 75 an hour, liking 2: `kRelationshipSTCDelta`, `kRelationshipLTRDelta`), till one's
  had all the fun they can, a need's pressing, something else is asked of them or the game's
  cancelled, or their way's blocked too often; on the queue it's "Play Tag" with the other's
  picture. `TAG_TEST=social|play|menu`, `TAG_BREATHE=1` (tests).
- **The packs' games and instruments**: pool tables (the cue fetched from the rack, shots
  round the table as the balls roll), dartboards, bowling lanes (the ball fetched from the
  return, bowled, and the pins' fall watched, in turn), karaoke machines with the microphone,
  the arcade cabinets, the claw machine, Whack-a-Gnome, skee-ball, horseshoe pits,
  shuffleboard, the mechanical bull, trampolines and sandboxes; and Late Night's grand piano
  and keyboard and drum kit (sticks in hand) and Into the Future's laser harp, each building
  its skill (Piano, Drums, Laser Harp, shown with the game's icons). Sims use each from the
  spot the game's own routing slots put them (the piano bench's side, the bowling lane's
  end, the pool table's edge), so the game's animations line up with the object, whose own
  half of each animation plays with them; a jukebox plays music to dance to.
- **Playing for tips, and an audience**, as the game's `MusicalInstrument`: a guitar, piano,
  keyboard, drum kit or laser harp outdoors or on a community lot can be played "for Tips",
  the guitar's case opened before the player or a tip jar set out (put away again after).
  Anyone else about may "Watch" someone play (visitors and townsfolk do by themselves):
  standing before them, liking them a little more each half hour, enjoying the music from a
  player of level five or better, and applauding (or booing) at each song's end. Played for
  tips, a watcher from outside the household may decide to tip every five minutes, at the
  player's level's chance (none below five; twice as likely from the Good and the Easily
  Impressed, half from the Evil, the Frugal and Snobs), walking up at the song's end to put
  in about ten simoleons a level for the household. `TIPS=1` plays the selected Sim for tips
  with a visitor watching (a test).
- **The instruments' music**, as the game's `BandInstrument` plays it: practising, a guitar,
  piano, keyboard, drum kit or laser harp sounds the game's music for the player's level (a
  fumbling start at none, eleven sets of loops up to a master's at ten), changing as they
  level up. From level six they know the game's compositions, three more a level (a
  Virtuoso at ten one of the master tracks too), and "Perform..." plays one through, by teens
  and up: "Performing A Love Since Forgotten" lasts as long as the song (a minute of the
  game's to its second), for nearly twice the skill of practising. The guitar's skill
  journal counts the compositions known (as the game reckons it, master tracks over and
  above) and performed. Skill descriptions read as the game words them for women ("found
  her muse").
- **Serenades**, as the game's `BandInstrument.Serenade`: on a guitar, piano, keyboard, drum kit
  or laser harp, someone who knows a composition can "Serenade..." anyone on the same lot
  they've a romance with, or are flirting with just now. They're called over (waited for an
  hour at most, the player warming up meanwhile) and stand before the player to "Listen to
  Gunther's Song"; the game's own "Guitar Serenade" social, judged by its rules, decides how it
  goes down. Taken well, one of the songs the player knows is played through to them; not, they
  turn it down and it's over. Either way it tells on the conversation and their liking, a
  partner who sees it may mind, and a wish to serenade someone can come true. `SERENADE=1|cold`
  has the selected Sim serenade a romance, or one who can't stand them just now (tests).
- **Brushing teeth** at a sink (the game's brushTeeth animation, toothbrush in hand) leaves the
  game's *Minty Breath* moodlet for four hours, as its `Sink.BrushTeeth` does. A *Sponge Bath*
  there (teens and up, the sponge in hand) washes them till they're clean, the game's 400
  Hygiene an hour.
- **Decor**: the things in the room a household Sim is in at home (or within ten metres of them
  outdoors) make it *Decorated*, *Nicely Decorated* or *Beautifully Decorated*, the game's
  moodlets, as the game judges a room: each thing's class's `EnvironmentScore`, the best in
  full and each after it less (in a big room the best counts half, and up to fifteen count;
  in a small one five), nothing for what's dirty, broken or burnt, and twice as much for a
  Snob.
- **Lawn flamingos and garden gnomes**, as the game's `Flamingo`, `GardenGnome` and magic
  gnomes: "Kick" one over (a magic gnome's "Kick Mysterious Mr. Gnome") from whichever of its two
  sides is nearer (its `_route_0_W` and `_E`, the far one with the game's mirrored clips), with the
  game's kick (`a2o_flamingo_kick`, a child's `c2o_`, its whoosh and voice), the ornament toppling
  as its half of the clip has it and left lying there (`floor_pose`), worth nothing to the decor
  till it's stood up again ("Stand Up", "Stand Mysterious Mr. Gnome Up": `a2o_flamingo_standup`,
  from the side it fell to). As the kick lands (`trigger_reactions_for_nearby_sims`), those about
  a flamingo react: four in five of a family kicking their own look awkward
  (`kChanceOfAwkwardReaction`), and those whose home it is boo anyone else; a gnome kicked shocks
  those about. Angry Sims kick one in a temper, the Neat stand them up again. Kept in saves.
  `ORNAMENTS_TEST=<instance>` with `ORNAMENTS_WHO`, `ORNAMENTS_AFTER`, `ORNAMENTS_PIE=1` (tests).
  The magic gnomes are up to tricks at night (`MagicGnomeBase.EnactTrickery`): once a night, at a
  moment of their own between nine and four (`kTrickeryStartHour`, `kTrickeryEndHour`), one on the
  household's lot vanishes in a puff of sparkles (`ep2GnomePoof`) and turns up somewhere else as
  the game's weights have it: by some other thing on the lot, likelier one outdoors, a plant or
  something dear (`GetGnomeDesirability`), up on a table or counter, by its favourite thing, by
  the dirtiest thing there having cleaned it (or a puddle mopped), by the television switched on
  or the stereo playing (`kChanceUseTV`), or just turned about; one kicked over is stood up again,
  and it waits a quarter of an hour while someone's at it. `GNOME_TEST=1` with
  `GNOME_TRICK=move|slot|favorite|clean|tv|stereo|pose` (tests).
- **Dirty surroundings**: dirty dishes left about, food left out until it spoils (eight
  hours) and a full trash can give nearby household Sims the game's *Dirty Surroundings*,
  then *Filthy Surroundings*, moodlets. A dish cleared away (picked up with the game's
  animation) has its scraps in the nearest trash can and goes in the dishwasher, if there's
  one working, or is scrubbed at the sink, carried there in hand (the game's carry animation
  over the arms while the legs walk); plates taken from a platter are carried to the table the
  same way. Once full, someone has to *Empty Trash* (neat Sims see to it, slobs never do),
  pulling out the bag, and an indoor can's bag is carried out to the trash can outdoors. A trash compactor holds three times as
  much. The outdoor can (the game's `TrashcanOutside`, never full) is knocked over by the
  Insane, by the Mean-Spirited, Evil and Inappropriate away from home and by the family's
  enemies (a bit of fun), and lies on its side, lid off, till one of the family Picks it Up (the
  Neat soon do); teens and up Rummage through other families' cans (once a day each, and never
  their own unless Insane): something turns up every eight minutes, seven things at most, into
  their inventory, from the game's lists by how well off the family is (old newspapers and
  trash for most, now and then a rubber ducky or teddy bear, a laptop from the very rich; a
  rock, gem, metal or seed fifteen times in a hundred). Smelly work, and the family seeing it insult
  them; anyone else is put off them. Knocked over is kept in saves. Dishwashers break now and then, and are repaired with the game's animations.
- **Dishwashers running**, as the game's `Dishwasher`: once the dishes are loaded it runs (the
  tuned `WashTime`: thirty minutes the cheap one, twenty the dear one), humming as it washes
  (`dwasher_running_lp_chp`) and chiming when it's done (`dwasher_done_chp`); loaded again
  while it runs, it starts over, and broken as it's loaded, it doesn't. Its noise (the game's
  `kNormalDishwasherBroadcastParams`: three metres, in its room) wakes a Sim asleep there with
  a Rude Awakening (not a Heavy Sleeper), and those awake there the first time cover their ears
  at it (the game's `BadNoise` reaction), stopping on their way to do it if they're passing; nor
  is it noisy loaded by a Heavy Sleeper. A Handiness 3 Sim can make the *Upgrade: Silent
  Running* (the quiet one's sounds, `dwasher_running_lp_exp`, and it disturbs nobody), and at 6
  *Unbreakable*. Reactions in general now stop a Sim on their way somewhere, then they carry on.
  `DISH_TEST=load|silent` (tests).
- **Fish bowls**: a fish from a Sim's inventory (fish now come in the game's qualities, a
  master angler often landing a perfect one) put in a bowl swims there, its own model
  turning slowly in the glass, and can be taken out again. It wants feeding: hungry a day and
  a half after the last time (when Sims feed it of their own accord), dead after three days
  unfed (the game's tuned 36 and 72 hours), belly up till someone cleans the bowl out; bowls are kept in saves, and
  bowls of perfect fish of different kinds count towards The Perfect Aquarium lifetime wish.
- **Paintings**: at an easel, *Paint ›* offers a small, medium or large canvas (longer to paint,
  worth more), and what a Sim paints is one of the game's own pictures, from the Painting
  skill's picture table: chosen by their skill, in their traits' version of it (an evil Sim's,
  a gloomy one's, a virtuoso's) and now and then a brilliant painting or a masterpiece at higher
  skill. While they paint, the canvas stands on the easel's ledge for its size, the game's
  work-in-progress strokes and then the picture. Stopped short, the painting's left on the
  easel as far as it came, as the game leaves it: its painter can *Continue* it where they
  left off, nobody else paints over it (by free will either), and the household can *Scrap
  Painting*; it's kept in saves. Finished paintings go in their inventory with
  their picture; *Hang on a Wall* holds
  one up in Buy mode to hang on any straight wall (not over a window or door), where it's the
  game's canvas at its size with the picture on it. Hung paintings can be moved or sold (for
  what they're worth), go back to the inventory if not put up, and are kept in saves.
- **Inventories**: each Sim carries what they've picked, caught, found and painted (finished
  paintings, amateur to masterpiece by Painting skill, go in the painter's inventory to sell
  or keep), in stacks on the
  Sim panel's Inventory tab (F9) with the objects' catalogue pictures (produce by quality);
  pick a stack to sell one or all of it, or to eat a piece of produce (a snack's worth,
  more for finer produce), or give it to another of the household ("Give to ›", the game's drag
  onto their portrait). Inventories are kept in saves.
- **Water**: the sea and the ponds ripple, reflect the sky and the sun's glints (more at
  grazing angles), deepen in colour with the depth of water over the ground, and turn clear
  and turquoise in the shallows with a line of foam on the shore.
- **Ponds**: the lots' own sculpted ground and water tables give Sunset Valley its ponds
  and lakes (Summer Hill Springs with its island and bridge, Central Park's twin ponds,
  Crystal Springs between its rocky hills, Stoney Falls, Pinochle Pond, the estates' pools);
  Sims walk around them and fish from the shore.
- **Building**: wall and room tools that draw along the lot's grid (straight or diagonal, with
  a live outline and price), the sledgehammer, floor tiles and staircases up to a new floor
  (stairwell opened, landing floored, Sims climb them; put together from the game's stair
  pieces with railings up both sides, in the house's own stair style or, on a lot with none,
  the one most of the town's houses have), and roofs over the rooms in the game's shapes (hip,
  gable with its gable ends, shed, mansard; chosen on the Roofs tab) in any
  of the catalogue's 27 roof patterns (the plain tiles recovered from each pattern's atlas of
  tiles, ridges and hips); closing off a room lays its
  floor and turns its walls' inner sides to wallpaper. Doors, archways and windows from the
  catalogue snap into walls and cut their openings; knocking a wall down sells what was in
  it. Works on an empty lot or the house that came with it, a floor above the top too, and
  every change is replayed from the save. A Fences tab holds the catalogue's 57 fences and
  hedges (pictured by rendering a piece of each; the patches' versions of them read too, past
  their materials), and the Half Walls button its 7 half walls (the catalogue's `halfWall`
  styles: a metre of wall with the style's cap, glass or lattice on top, as the game's engine
  draws them). The fence tool drags runs along the grid
  (straight or diagonal, posts at the ends, standing on the ground out of doors), Ctrl+drag
  takes them down, and Sims walk round them. The pool tool digs a pool out of doors (§40 a
  tile, never under a floor or a garage): the ground opens over it, a coping goes round it
  and the terrain round its edge is laid along the lot's grid; Ctrl+drag fills it in. The
  panel's Create Curved Pool opens the game's adjustable curved pools beside it (the panel
  widened as the game's `CurvedPoolAdjustable`): Convex or Concave, and sliders for the
  piece's width and depth (1 to 5 tiles, the numbers beside them); a click lays the piece
  there (, and . turn it): a convex one a pool's corner rounded off on a quarter ellipse as
  big, a concave one an inner corner filled in to the curve, the pool dug where it reaches
  (§40 a tile anew) and filled in where it doesn't; its floor, water, tiled side and coping
  follow the curve, the ground laid back over its dry part. Ctrl+click fills a piece in.
  `BUILD_POOL=1` with `--build`, `POOL_RECTS`, `POOL_CURVES=<x,z,w,h,corner,concave>;...`,
  `CURVE_SIZE=<w>x<h>` (tests). Pool
  ladders from the catalogue snap to a pool's edge, and Sims swim in the pool they stand
  at (a lot's other pools are left alone). The Foundation tool (the game's Foundations panel)
  drags out a foundation to build on (§20 a tile): the ground floor raised the game's 0.75 m
  over the highest ground under the first one laid (the starter deck staying where it stood,
  walls built on the deck standing on it), the foundation's brick sides round its edge and
  none between tiles laid side by side; not under walls, a staircase or a pool, and before
  the house's walls go up; Ctrl+drag takes it away again where no room stands on it. Sims
  step up onto it as onto the game's own houses' foundations. The panel's Diagonal tool lays a
  foundation turned 45°, for a diagonal house: a diamond dragged out as the Diagonal Room tool's,
  its whole tiles and the half tiles its edges cut across (§10 a half), its sides along the
  diagonals; a half tile of the starter deck under its edge goes up with it, the deck's other
  half left where it stood. The Basement tool (the game's
  Basement panel) digs a basement (§60 a tile): its floor a storey under the ground floor,
  walls round the dug area and none between tiles dug side by side, never under a pool or
  paving; Ctrl+drag fills it in. Page Down goes down into it, to look or to build: walls
  there stand on its floor, and staircases lead up from it to the floor above (its stairwell
  opened, a landing at the top), Sims going down and up them. As the game's houses' basements,
  it's open to look into where the ground floor's over it, under the ground elsewhere. The
  panel's Diagonal tool digs one turned 45°: a diamond dragged out as the Diagonal Room tool's,
  its whole tiles and the half tiles its edges cut across (§30 a half), its walls along the
  diagonals (each tile's two halves one wall, corner to corner); dig the other half and the
  diagonal comes down. Rooms are found triangle by triangle, so a diagonal room walled over it
  (or anywhere) is floored to its walls, its half tiles and all, its walls' insides facing it,
  and roofed in the household's style turned with it (a hip, gable, shed or mansard roof over
  the rectangle its triangles make on the grid turned 45°).
  A Terrain tab paints the ground on the lot with
  the world's own terrain paints (pictured from their textures), in three brush sizes, or
  erases back to how the world had it; its terrain tools raise, lower, flatten and smooth the
  ground (not under the house, the pool or anything standing on the lot, nor at its edges).
  Paint and sculpted ground are kept in saves.
- **Sound**: the game's own audio, converted once (EALayer3 rewrapped as MP3, EA-XAS decoded to
  WAV): object sounds and Simlish voices cued by the animations, footsteps by floor and
  shoe, interface clicks, stings for promotions, weddings and other moments, birds by day
  and insects at night, music for the menus, Create-a-Sim and buy mode, and the radio
  stations on stereos: turned on and off as the game's are (a Sim presses the button), kept
  playing until turned off (dancing to one turns it on), and "Change to..." any of the game's
  stations there and then.
- **Careers** from the game's own career tables: all eleven base-game careers (Professional
  Sports included) with every level's title, pay, hours and workdays, and the part-time jobs
  (bookstore, grocery, spa, mausoleum) for teens; and the packs' careers from the same tables,
  each worked at its own rabbit hole as the game's rabbit holes take on their `CareerLocation`s:
  Education at the school, Film (and part-time film) at the film studio, Fortune Teller at the
  Gypsy wagon, Video Game Developer at the business office, Sports Agent at the stadium, Art
  Appraiser at the Hideout, Astronomer at the observatory, the Bot Arena's, and the science
  lab's part-time alien test subjects (a combined rabbit hole, Bridgeport's City Hall, Police and
  Military, is worked at as each of them). A metric asking for a social group's influence isn't
  held against them. The listings offer only careers worked somewhere in the town (the game's
  `Locations.Count > 0`). Careers branch where the game's do
  (Criminal into Thief or Evil, Music into Electric Rock or Symphonic, Law Enforcement into
  Special Agent or Forensic Analyst): the promotion there asks which path to take. Jobs are
  found as the game's are: "Find a Job" in the paper (three openings a day, the game's
  tuning) or "Find Job" on the computer (five), the same all day, in the game's Available
  Jobs dialog: the career and the job, its pay, hours and workdays (today marked), what the
  listing says, the career's icon and the Sim's face, arrows through the openings, Accept
  Career or Cancel, the game standing still meanwhile.
- **Performance at work** as the game's careers judge it: each level's own metrics from the
  career tables (mood, how well they get on with the boss or co-workers, a skill), each
  scored from -3 to +3 against the level's mappings, their average moving performance by
  the career's own flow every hour at work (14 an hour at best for most, 8 at the top
  levels), with the tone's, the Ambitious's (+2) and a Multi-Tasker's (+3) on top. A boss
  (where the level has one) and co-workers (as many as the career has) come with the job,
  from the town's Sims, the same career's first, then whoever's out of work, hired (a boss
  at level 5 or better); Suck Up to Boss warms the boss 3 an hour and Hang With Co-Workers
  the co-workers 5 between them, more with Charisma and two and a half times for a Schmoozer.
  Promotion comes at the shift's end at full performance, with a bonus of the career's
  hours of the old pay the first time at a level (12 for most, 24 for a criminal), a raise
  instead at the top; now and then a raise for good work (1% likely at nothing, 25% at the
  best, twice as likely for the Lucky); below -50 the boss warns them and two days on they're
  demoted if it's no better, at -100 at once (fired from the first level), with the fun it
  costs. Pay is for the hours actually there; a missed shift costs the career's 10 an hour
  of it (a fifth for a Vacationer). At work the job's own stress drains fun (none for a
  Workaholic), lunch halfway through and the bathroom there, company 10 an hour. Talking
  with the boss, "Discuss Work" raises the talk of pay (the game's *Work Pay* topic, as any
  of its socials' results raise theirs), and then "Ask for Promotion" and "Ask for a Raise"
  go by the game's own rules: liking 60 and performance 75 for a promotion (40 for a
  Schmoozer, less liking with Charisma), 60 for a raise; promoted at once, or 15% more an
  hour. Working hard till fun runs out leaves them Overworked and back to working normally.
  The packs' careers count their own: a teacher's lectures (Education, levels 6 and up: Give
  Lectures at work, one every hour and a half; Give Lecture at the school, seven till five, §200,
  the week's counted as meetings are), a game developer's hours of games played (at arcade
  machines, which now train the Arcade Machine skill, and researching games at work); and their
  own study tones, at the tuning's rates (a fortune teller's Study Body Language, Logic, and Peer
  Into Unknown, Alchemy; an art appraiser's Practice Painting from level 6; the Bot Arena's Tinker
  With Spare Parts and Practice Catch Phrases; a game developer's Work Research and On the Job
  Training, the engineer's Logic, the artist's Painting), the packs' skills kept in saves.
  An Art Appraiser scans paintings and sculptures ("Scan Art", ten minutes with the pack's art
  scanner in hand, a quarter of an hour between scans), each counted; a Bot Arena game warden
  promotes the next competition (the pack's "Promote Upcoming Competition"); a fortune teller gives
  private readings from level 2 ("Perform Private Reading", the pack's clips: taken up six times
  in ten, a Mystic more, not by the same Sim again within eight hours; terrible to great by the
  tuning's odds for their level and branch, a Supernatural Skeptic's always terrible; the client
  left with Complete Nonsense, Taking Precautions, It May Come True or Total Believer; §15 to §150
  from someone not of the household, a Mystic's half again to three times as much from level 6;
  the game's words for each). `UNIFORM=<career>:<level>[:<branch>]` (tests).
- **Career events at work**, from the game's own table: each work day may bring one, as
  likely as the game rolls it (none as likely as every candidate not coming): a raise for good
  work, a Loser's bad day, or one of the career's own at their level and on their path — a
  message in the game's words with what it gives (performance, a raise, a promotion, liking
  with the boss or co-workers both ways, money, a moodlet: Stressed, Winner, Overworked, I Am
  Beautiful, Sugar Rush, Garlic Breath and others), a choice put in the game's two-button
  dialog with its own answers (yes might come off or not, by its chance and the mood or skill
  it asks; no has its own outcome), or a career opportunity offered in the game's
  opportunity dialog. Each comes at a time in the shift, only while they're still there.
- **Career uniforms**: Sims head off to work in their level's uniform from the game's own
  outfits (suits, chef's whites with toques, police blues with the peaked cap, lab coats,
  scrubs, fatigues, the henchman's mask) in the outfit's own colours and fabrics, with their
  own hair colour under a hat. They come home in it and change for bed, a swim or a workout.
- **Changing clothes**: a dresser's *Change Into ›* puts a Sim in their everyday, formal (the
  wardrobe's suits, tuxedos and cocktail dresses among them), sleep, athletic or swim wear,
  or their career's uniform, kept on until it's time for something else; *Put On Uniform... ›*
  (the game's `PutOnUniform`) offers each uniform their career's had them wear so far, named for
  the last level that wore it, the highest first (a Grunt's fatigues, a Wingman's flight suit),
  put on with the spin and worn till they change (work puts on the level's own); *Plan Outfit*
  opens the wardrobe for their age and gender, for any of their outfits (everyday, formal,
  sleepwear, athletic, swimwear: they put it on to plan it; hair, tops, bottoms, outfits and shoes, the
  base game's first, pictured by the game's Create-a-Sim thumbnails), the Sim dressing in
  each piece as it's picked. A mirror's *Change Appearance* does the same for their looks:
  hairstyle and hair colour, facial hair, glasses, lipstick and eye shadow.
- **Mirrors**, as the game's: besides *Practice Speech* (rehearsed as talk to the glass) and
  *Change Appearance*, teens and up can *Gussy Up* (primping, then Attractive for five hours:
  romance goes better) or *Check Self Out*; Snobs *Admire Self* (I am Beautiful after);
  children, and the Childish of any age, *Play with Mirror*, pulling faces for fun. Snobs and
  the Flirty go to their reflection of their own accord, and the Childish to make faces in it.
- **Blinking**: Sims blink every few seconds (the rig's eyelid bones closing over the eyes on
  top of whatever they're doing), and sleep with their eyes shut.
- **Looking at each other**: in conversation a Sim's head turns towards the other's face on
  top of their animation, within a natural reach, easing round.
- **Pie menus** in the game's own bubbles (its `HUDPieMenu` layout): the first option at the
  top and the rest round clockwise, each in the bubble whose place is nearest (its tail or
  groove towards the middle) widened to its words, lit under the pointer with the game's own
  pictures and colours; the acting Sim's face in the middle (what was clicked named beneath
  it), with submenus ("Have Breakfast...") for long lists, opened where their option was
  clicked with the game's return button in the middle, named for them, back to the menu
  before. A menu that would go off the screen is moved onto it, the pointer with it, as the
  game's are. The interaction queue at the top left and the
  notices at the top right are the game's own too: each queued action in its frame with the
  object's picture or the other Sim's face, the running one's progress bar, a cross to cancel
  (an interaction stopped part way still plays its ending, as the game's exit does: the book
  closed, the lid put back on, up out of the seat);
  each notice a speech card with the Sim's face or a system card, closed with its cross. The
  notices are kept as the game's `NotificationManager` keeps them: under its Information and
  Chatty tabs (glowing with news), one on show at a time with the page arrows and numbers back
  through the rest, the newest shown half a second after it comes; the panel slides shut ten
  seconds on (longer for long words) unless pointed at, and its toggle tab opens it again. A
  notice not on show goes two minutes on. The game's lessons (its tutorialettes) come up there
  too, under the Lessons tab, the first time something comes up (Buy mode, a job, the bills, a
  pregnancy...): the game's note asking whether to learn about it, Yes opening the Lessons
  dialog at its lesson (every lesson listed, with its pages of words and pictures), Later
  putting it off, Never putting it away; the options' Enable Lessons and Reset Lessons as the
  game's.
- **The game's own main menu**: the game's `GameEntryMainMenu` over its picture of town (cropped
  to cover any screen shape), with the logo. With saved games: the saves along a strip in
  the game's frames (arrows and the wheel to scroll), the newest chosen; the chosen save's
  name, household, game time and date; Play Now. Each save keeps its own pictures, taken as
  it's saved (the lot as the player was looking at it, and the family's faces side by side),
  shown on the strip, beside the save and on its loading screen. New Game (or no saves yet): the town from
  the game's drop-down list of the home towns installed (the newest pack's chosen first, as
  the game does), each with its own picture and description read from its world file; Play
  Now. The round button opens the game's popup menu: Options and Quit. A newer interface
  layout than the one converted is converted again while the menu waits. Loading a town shows
  the game's loading screen: the town's own loading picture (Twinbrook's, Bridgeport's...),
  "Welcome to" the town or the saved household's name, the game's tips (its own and the
  packs') changing every ten seconds, and the green load bar; a first run's conversion is
  written under it. Options (from the menu or the puck's "…" button, which opens the game's
  popup menu: Save, Save As, Edit Town, Options, Quit to Main Menu, Save and Quit, Quit) is
  the game's Options dialog: its tabs with their icons; Sound (the voices', effects', music's
  and ambience's volumes on the game's plumbob sliders, each with its Mute box); Game Options
  (free will off, low or high; aging on or off; the lifespan, short to epic, with the Sim days
  a life lasts and each life stage's days); Graphics (full screen; the screen size, from the
  sizes the monitor has room for; edge smoothing off, low, medium or high, two to eight samples
  as far as the graphics card goes; lighting and shadows; the draw distance, low, medium or
  high, how far the view's clear before the haze closes in; the rest drawn at their best and
  shown so); OK keeps the
  changes, Cancel drops them, Restore Defaults puts a page back. The game's own dialogs ask
  its questions: an opportunity offered (the Sim's face, the opportunity and "for <Sim>", its
  description on the game's card, objective and reward, OK or cancel), a teen's lifetime
  wish (the wishes' icons along the chooser's slots, the chosen one's name and what it asks),
  and the lifetime rewards shop (the game's table of rewards with their icons and costs, those
  out of reach shaded, the points to spend, Purchase and Close).
- **The game's own Create a Sim**: the Sim stands in the game's own dressing room (its CAS room
  model: the window and its view, curtains, the dressing mirror, the plant and the rug on the
  wooden floor), framed by the game's puck (turn and zoom, the household's Sims along the
  skewer by their ages' figures, Add a Sim, the "…" menu, cancel and accept) and its character
  sheet (Basics, Hair, Face, Clothing, Personality, Randomize), each opening the game's panel:
  Basics (names typed in place, the random-name dice, gender, the supernatural type menu, age
  buttons, the skin tone slider over a ramp of the tones, weight and fitness); Hair (the
  styles in the game's item cells three across, scrolled to the one worn, with the item
  grid's scroll bar; the hair colours' swatches; facial hair for grown men); Face (head and
  ears, eyes, nose and mouth, each with the game's picture of it, the hotspots of its parts and
  their sliders; the eyes' colours; eye shadow and lipstick); Clothing (the outfits down the
  side, tops, bottoms, outfits and shoes across the top, a row for each item with the game's
  own picture of each of its colourways, turned by the row's arrows); and Personality (the
  traits in their sockets and the game's traits picker by its groups, the six lifetime wishes
  that suit them, favourite food, music and colour from the game's grids, the three voices).
  A household of more than one is accepted through the game's Sims and Relationships screen:
  the family tree, and a Sim dragged onto another asks what they are to each other.
  Add a Sim opens the game's add menu: a new Sim, or Play with Genetics (`CASGenetics`): a
  father and mother from the household, the child's gender and age, Create Baby (a skin tone
  between the parents', one's hair colour and one's eyes, a face between theirs) and Accept, the
  child joining as their son or daughter (and their other children's sibling).
- **Create a Pet**, the Pets pack's half of Create a Sim, in the game's own panels: with the
  pack, Add a Sim has its pets' menu (a Sim, a horse, a dog or a cat, or genetics), and a new
  pet joins the skewer after the Sims (up to six, ten in all, as `kMaxPetsPerHousehold`) with
  the game's picture of its breed, standing in the dressing room in the Sim's place (framed for
  its size, turned by the puck). The game's pet sheet (`CAPPetSheet`, the species' buttons)
  opens Basics (`CAPBasics`: its name typed in place, the random name, male or female; grown,
  as Create a Pet makes them), Breed (`CAPBreeds`: the game's breeds list, `CAPPetBreeds` from
  UI.package, the mixed breed first and the rest by name, each with the game's own Create a Pet
  picture of it and its name, scrolled by the wheel or the grid's bar; dogs' big and little
  lists) and Character (`CAPCharacter`: its traits in their five sockets, the game's traits
  picker for the pack's traits of its species, opposites greyed, or a random set) and
  Accessories (`CAPAccessories`: a cat's or dog's collars, a horse's bridles, saddles and the rest,
  a row of each kind under its name with the game's pictures of them and none, what it wears
  lit; a click puts it on in place of the other of its kind, on the pet in the room in the part's
  own colours); and Shape (`CAPFBDBasic` and `CAPFaceBody`: the species' tabs for the full body,
  body, head, eyes, snout and ears, those it has shapes for, and the chosen one's shapes, the
  pack's compound blends, two by two with the game's own pictures of each for the pet's species,
  age and sex; a click shapes the pet so, the shape's blends laid over its breed's, one shape a
  region, the latest over the rest; Advanced, `CAPFBDAdvanced`: the species' minimap, its head or
  its body, a region clicked where its picture is, as the game's hit masks find it, and the
  region's sliders in the game's rows, the pack's blend units, BUNI: the species' own and those
  cats and dogs share, both ways or one, set from the pet's blends and shaping it as they move,
  kept with the pet; a shape picked after sets its blends afresh); and Coat (`CAPCoat` in its `CAPCCMBasic` frame: the coats of
  its kind, each breed's, two by two with the game's pictures, a click giving the pet that coat on
  its own build, as the game's `colorationOnly`; under them, colours to shift the coat to, the
  picker for any other, the bin back to its own: its hue the colour's and its markings kept,
  lighter and darker as they were), the frame's Tail, and a horse's Mane and Feathering
  (`CAPColoringTMH`: the kind's tails, manes or hoof hair with the game's pictures, a click putting
  one on; Feathering's first cell bare hooves, as the game's empty cell), and a cat's or dog's Fur
  Shape (`CAPFurShapes`: the pack's fur shapes for its species, `GetFurBlends`, but the one the
  game keeps back and `deltaOld`, two by two with the game's pictures, the blend's own name as its
  tooltip; a click gives the pet that fur at `kMaxHairLength`, its breed's let go, lit as the game
  lights it). Coat's Advanced (`CAPCCMAdvanced`) works on the coat as the game's pelt layers:
  the base and each region and marking over it (the breed's own to begin with: each layer its
  part's mask, its colours by the mask's channel, and its opacity, as the outfit's presets have
  them), listed top first in the game's layer cells with their parts' pictures and colours; a layer
  clicked is the one worked on, the colours under them recolouring it (each channel as much lighter
  or darker than the first as it was; Color for any colour; the bin for its own again) and Opacity
  how much it shows; New opens the bin of the kind's Regions (those of the region clicked on the
  game's region map, found by its pictures' hit masks) and Markings, a click laying one on top;
  Copy and Remove (never the base), ten at most. The pet's coat is painted from its layers as they
  change, as the bake paints the breeds' (shared `paint_coat`), and kept with it. Its Blends tab
  (cats and dogs) mixes the fur shapes: each in the game's `CAPFurBlendItem` cell with its picture
  and a slider for its share of the fur, the difference taken from the default shape first and
  then the rest in proportion (`RequestSetFurBlendValues`), and Total Blend for how long the fur is
  altogether (`kMinHairLength` to `kMaxHairLength`); the pet's fur reshaped as they move.
  `CAP_PELT_BLENDS=<shape>:<share>` (tests).
  A marking worked on shows the game's marking map in the region map's place: the species' rug
  with the square where the marking lies on the pelt, dragged inside to move it, at its edge to
  resize it and outside to turn it; the marking painted as the `PeltMarking` complate lays it
  (its mask drawn into the square, turned, within the kind's border killer). `CAP_PELT=<part>[:<r,g,b>]`,
  `CAP_PELT_BIN=markings|<region>`, `CAP_PELT_PLACE=<turn>,<sx>,<sy>,<tx>,<ty>` (tests). Its Coats tab
  (`InitCoatsPanel`) lists the species' breeds' coats (a dog's and a little dog's both) and those
  the player has saved, a click giving the pet that coat's layers (`colorationOnly`); Save keeps
  the pet's layers as a coat of its own (kept between games beside the saves, `coats.json`, as the
  game's user uniforms; pictured painted from its layers), Delete takes one away.
  `CAP_PELT_COATS=1|save`, `SIMS3_COATS=<file>` (tests). Every breed is built as the
  game builds it: its outfit's
  face and body blends (a Chihuahua's large head and short muzzle, a Great Dane's deep chest and
  long legs), their bone adjustments for its kind added to its skeleton under its animations,
  and their geometry on its meshes by vertex id (the face blends' BGEO deltas, and its fur shape's
  long hair: the version-7 blends' GEOMs, a Chow Chow's ruff, a Schnauzer's beard), normals and
  all; Advanced's sliders move both.
  Randomize draws another pet of its species. The pets come home with the household, wearing
  what they were given, shaped and coated as they were (kept in saves). Adopted pets are of the
  listed breeds too. `CAP_TEST=<kind>[:basics|breed|character|picker|accessories|shape|coat]`
  with `CAP_SHOT=<png>`, `CAP_WEAR=<part>,...`, `CAP_BREED=<outfit>`, `CAP_SHAPE=<shape>,...`,
  `CAP_REGION=<region>`, `CAP_COAT=<outfit>`, `CAP_TINT=r,g,b`, `CAP_CCM=tail|mane|hooves|fur`,
  `CAP_PICK=<n>`, `CAP_ADV=<region>`, `CAP_SLIDE=<slider>:<value>` (tests).
- **The game's own Play Flow**: a new household chooses its home as in the game: the speech
  bubble's instructions ("Choose a place to live!", then "Let's play!" with Play, Cancel back to
  Create a Sim or to choosing again), the play flow puck (turn the town, options), the bin of the
  homes for sale with each lot's picture, and a click on one (or on its lot on the map) putting up
  the game's Purchase Lot dialog: its picture, name, size and description, furnished or
  unfurnished at their prices (the unfurnished house keeps only its doors, windows, stairs and
  fireplaces), the household's funds (the game's §20,000 and more by each Sim's age) and Purchase,
  greyed when it's out of reach; the price comes out of the funds on moving in.
- **The game's own Edit Town**: the game's Edit Town puck (Return to Game, turning the town,
  options, the select and bulldoze tools), its library bin along the bottom (the household bin, and
  the town's houses to put a copy of on an empty lot, in the game's bin cells), lots picked on the
  map putting up the game's info panel (the family portrait, name, funds and story; the lot's
  picture, name, size and description; Evict, Switch To, Change Lot Type, or Place for what's in
  the bin), and the game's own dialogs to confirm: Confirm Household Eviction, "Are you sure you
  want to change your active household?", the bulldoze warning, and Change Lot Type's residential
  or community choice with its kinds of community lot.
- **Family inventory**: in Buy mode an object picked up off the lot goes into the household's
  family inventory by the game's Family Inventory button (or a click on its grid); the button
  shows the inventory in place of the catalogue, in the game's cells, each object taken out to
  put down free (back in if it isn't), with Sell All. It's kept with the game and goes along when
  the household moves or another is played, and Edit Town's Move Out With Home packs a household's
  furniture into it.
- **Collections**, as UI.dll's `BuyController` and its dialogs have them: Buy mode's Collections
  button brings up the game's collections pane, the game's own collections (the install's
  `Collections` packages: each pack's things, Eco Glam, Seaside Summer, Simply Elegant and the
  rest) and the player's, in the pane's grid of icons (turned by the wheel), the one chosen's
  objects beside them in its order. Create New Collection and Edit This Collection put up the
  game's `EditCollection`: the name typed into its box (its words asking for one while it's
  empty; Accept needs one) and one of the scrapbook's 36 pictures for its icon, in the grid's own
  colours. Delete This Collection asks first, in the game's words. Organize Collections and
  Organize Contents put up `OrganizeCollections`: each dragged to its place, its picture under the
  pointer, before or after another as the insertion handle shows. The catalogue preview's Add to
  Collection puts up `EditCollections` to choose the collection for the object in hand (the
  last chosen to start with, or a new one), and Delete Item From Collection takes the one in hand
  out again. The game's own collections can be put in order, not changed. They're kept between
  games in `collections.json`, as the game keeps them in the player's folder rather than a save.
  `BUY_COLLECTION=<n>|last`, `COLL_TEST`, `COLL_DIALOG`, `COLL_TYPE`, `COLL_ACCEPT`,
  `CLICK_AT`/`CURSOR_AT`'s `d<x,y>` and `u<x,y>` drags (tests).
- **The game's own HUD**: the live-mode interface is the game's, drawn from its own layouts
  (`UI.package`'s window trees, pictures and fonts: every caption in its Helvetica Rounded),
  and driven as its own interface code drives it: the puck at the bottom left (live, buy and
  build; the camera's orbit, zoom, tilt and views; walls up, cutaway or down; floors; the
  household's funds; the snapshot and options buttons), the Sim display (the selected Sim's
  bust; the clock's pause, play, fast and faster buttons with the day and time, the season
  and weather on hover; the mood meter filled and coloured by the game's own thirds and
  tuning, glowing in the band that earns lifetime happiness; the moodlets in the game's
  green, red or grey cells with their time left, scrolled three by two; the offered wish
  in its staging area, paged and clicked to promise, the four promised wishes in their slots
  (right-click an offered or promised wish to dismiss it; both lists, their rewards and
  the next-offer timer survive saves)
  and the lifetime wish in its frame), the skewer of the household's faces up the left, each
  ringed in its mood's colour (click to select, again to go to them), and the info panels
  under their tabs: the motives' bars filled and coloured as the game's (green, fading to
  amber and red as a need runs low); Skills (each skill's icon and its level in the game's
  bubbles, its journal a click away; the wheel scrolls); Simology (the name, the age bar from
  this life stage's icon to the next's with the days left on hover, the traits with their
  icons and meanings, the favourite food, music and colour, the family tree button); Career
  (the job's icon and title, its pay, hours and working days, the time till work, the
  performance meter up or down from the middle with the game's arrow showing which way it's
  going at work, and the level's performance factors, each with the game's face from
  horrifying to outstanding and what it means on hover; school and its grade for children and teens;
  at work, its button chooses how they work); Inventory (the stacks in the game's cells with
  their pictures and counts, each clicked for its menu: sell one or all, eat, hang, place;
  the cell phone opens the phone, the green book the collection journal); Relationships (a
  card for everyone the Sim knows: their portrait, the relationship bar out from the middle,
  the state's icon from stranger to spouse, a relative's, co-worker's or visitor's mark; the
  last one talked to first; all, family, friends, co-workers or visitors; sideways with the
  wheel, a click takes the camera to them); Opportunities (the career, skill and special
  slots with their icons or the game's empty-slot pictures and words, the chosen one's task,
  time left and description; a right click cancels one); Lifetime Rewards (the happiness to
  spend, the rewards bought with their icons and meanings, and the button to buy more).
  Buttons light up, press and grey out with the game's own pictures. The Sim's own menu has their phone too.
- **The game's own Buy Mode catalogue**: its function categories and subcategories, and its
  room pictures with clickable furniture groups, from `BuyCatalog` and each object's OBJD
  flags. The original catalogue cells expand upwards, scroll with the wheel, and use the
  game's skinned scrollbar (arrows, paging and draggable thumb). The preview shows an object's
  picture, name, price, description and design swatches; unaffordable prices are red. The
  day/night button previews the lighting without changing game time, and the grid button
  shows or hides the home lot's rotated tile grid. Shopping stays paused and restores the
  previous speed on return to Live Mode, including a game that was already paused.
  Objects snap to quarter tiles on the lot's own grid, on the floor in view, with a green or
  red placement outline; objects must fit inside the lot, upper-floor furniture needs floor
  underneath (including diagonal tiles and interior gaps), and ordinary furniture cannot
  overlap a pool or straddle a wall. Hold Alt for free positioning between grid points.
  Placement checks use the floor actually hit by the pointer. Moving furniture keeps the original
  object, with its upgrades, breakage, contents, lights and animated parts; cancelling puts it
  back intact.
  Buy and Build Mode's undo/redo buttons (Ctrl+Z / Ctrl+Y, or Ctrl+Shift+Z) share a history for
  furniture purchases, moves, designs and sales; walls, rooms, floors, stairs, fences, pools,
  wallpaper and roof patterns; and terrain painting/sculpting. Each held terrain brush is one
  edit. Undo restores funds, save records and original furniture entities, including doors and
  windows sold during demolition. Up to 100 transactions are retained across Buy/Build switches;
  returning to Live starts a fresh history. Finish a brush stroke or put down/cancel an owned
  object before reversing a transaction.
  Purchase wishes settle on return to Live Mode, for purchases the household actually kept.
  The Design Tool (R in Buy/Build) edits an existing object's presets and colours in place:
  Apply/Enter commits, Cancel/Escape restores the original, and Buy Mode undo reverses the edit.
- **Build Mode navigation**: the original house diagram opens walls, wallpaper, floors, doors,
  windows, roofs, fences, stairs, pools and terrain tools. The original puck provides mode,
  camera, floor, wall-view, lighting and grid controls. Wall/room, rectangular-pool,
  foundation and basement tools use their original panels and Back button; catalogue browsers appear above the navigation.
  Floor and wallpaper catalogues use the original Build panels and expandable thumbnail grids,
  with wheel/skinned-scrollbar navigation and single-surface/room-fill buttons. Pattern names
  and prices appear on hover; selecting one retains its colour presets and Create a Style.
  Original material tabs filter by the catalogue's own category flags (wood, tile, paint,
  wallpaper and the other wall/floor groups), with All restoring the complete list. The
  diagram's doors, windows, arches, columns and fireplaces open the game's Construction
  catalogue, and its trees, shrubs, flowers and rocks the Gardening catalogue (their tabs and
  expanding grids, sorted by the objects' own build categories); trees, shrubs and flowers are
  planted from their species' billboards, bought, moved and sold like any object. The
  diagram's gate opens the gates alone (single and double), each set into a fence as a door
  into a wall, in the fence runs it replaces (on the ground or a deck), Sims walking through it.
  The diagram's terrain paint and terrain sculpt open the game's own terrain panels: Paint and
  Erase, the brush's six shapes (small, medium and large circles and squares, outlined on the
  ground as they are) and its softness slider (how firmly the brush works to its edge), and the
  world's paints in the build catalogue's grid (two rows, the wheel or its bar to scroll);
  Raise, Lower, Level, Soften and Flatten Lot (the whole lot back to its own level at a click,
  clear of the house and what stands on it), with the same brushes. The Water tool (also the
  diagram's Ponds) pours water into ground that's been lowered: a click fills the hollow under
  it a quarter metre deeper (from its bottom, or from the water there), as far as the ground
  under that level reaches; Ctrl+click drains it a quarter metre. Water won't spill off the lot
  or run under the house. It's the lot's own as the towns' ponds are (a level at each grid
  point), drawn with the ponds' water against the ground as it's now sculpted, kept off by Sims
  walking, undone and redone, and kept in saves. `POND_TEST=<x>,<z>[,<clicks>]` (tests). `BUILD_PRESS=<diagram
  button, hex>` (tests).
  The diagram's roofs, fences and half walls open the game's own catalogue panels too, each
  with the build catalogue's grid: Roofs (auto-roofing on or off, Remove All Roofs, the Roof
  Pitch slider making the household's roofs shallow to steep (about 15 to 60 degrees, the shed
  and mansard in proportion), and its tabs for the roofs' shapes (hip, gable, shed, mansard) and
  their patterns); Fences (the catalogue's fences, with the game's own Build catalogue pictures,
  baked from its thumbnails, else a piece of each rendered; Gates opens the gates); and Half
  Walls (likewise, its wall tools and Wallpaper button going to those). Pitch and auto-roofing
  are build ops: undone, redone and kept in saves. `ROOF_PITCH=<rise per run>` with `--build`
  (tests).
  The diagram's stairs open the game's Stairs panel: the catalogue's staircases (CSTR: the base
  game's and the packs', their names and prices read from them, a step's price), each with the
  game's own picture (the catalogue keeps it with one of its twins), auto-railings on or off,
  and the Railings page with the catalogue's railings (CRAL); a staircase goes in in the one
  chosen with the railing chosen (else its own, by name), its pieces baked with the fences'.
  Its Elevators button opens the catalogue's elevators (the deco elevator, a floor's doors at a
  time, and the tube elevator); stops stacked on one shaft join the floors they stop at, ridden
  between (a tube's top one on up to the floor over it), for the lot's own and those bought. The
  collections' tabs are put away while a panel's back button is up, as the game's.
  The panel's spiral tab opens the catalogue's spiral staircases (the game's pictures and
  prices), set down as objects are; one bought cuts the floor over it away round its steps (all
  but the quarter its top step lands on) and joins the two floors, climbed with the game's clips.
  `STAIR_STYLE=<n>` with `--build --storey`, `SPIRAL_PLACE=1` (one bought in the household's
  house where two floors are open) (tests).
  The pool panel's Pool Objects opens the build catalogue's grid of the pool's things (the
  catalogue's ladders, diving boards, slides, waterfalls, loungers, the pool bar and lights), and
  the walls panel's Half Wall button the half walls.
  The Foundations panel has the catalogue's foundation kinds (CFND: Foundation, Deck, Platform,
  read from the packages, each its sides' own covering drawn), the household's foundation
  put in the one chosen (an undoable build op, kept in saves).
  **Blueprint mode** (the tool holder's blueprint button): the game's ready-made rooms (its 47
  home `bp…` catalogue objects, each a `Blueprint` of walls, floors, furniture, doors and
  windows, baked with every covering drawn), by room kind in the game's `BlueprintCatalog` tabs,
  each with a plan of it and its name and price ("Kitchen - Dated (4x4)", §3047). Chosen, the
  room follows the pointer outlined on the floor in view (green where it fits and is
  affordable), turned a quarter at a time with , and .; a click builds it: walls with each
  side in its own covering, the floor (closing the room lays it, in its covering), doors and
  windows set in the walls, and the furniture placed (what goes on surfaces in their slots),
  for the blueprint's price. `BLUEPRINT_TEST=<n>,<x>,<z>[,<turns>]` (tests).
- **Interface**: the game's own icons and words — moodlets (name, description, time left),
  traits (Create-a-Sim and the Sim's panel) and wishes — read from the game's tuning tables
  (`GameplayData.package`) and string tables, with tooltips on hover. Sims' portraits are
  photographed live (a small studio camera with its own light and backdrop, retaken after new
  clothes or a birthday) for the household buttons, ringed in each Sim's mood colour, for
  balloons about someone, and for the Relationships panel (R): everyone the Sim knows with
  what they are to each other and friendship and romance bars.
- **Learning about each other**, as the game's: a Sim learns another's trait when the way a
  social went turned on it (a joke falling flat on someone with No Sense of Humor), when the
  social's outcome names it (Get to Know with a Charismatic Sim), and a quarter of the time in
  the conversations the game marks for it (Chat, Get to Know, Deep Conversation, Tell Story...).
  Charismatic Sims getting to know someone learn one half the time. The household's learning
  is told in the game's words ("Bella learned that Amy is Artistic."), and the Relationships
  panel shows each Sim's traits as far as they're known (the rest "?"; the household's own all
  known). Known traits are kept in saves. The game's Get to Know (its "Share Interests") now
  goes by its own rules.
- **Saves**: a game saves (as JSON in `saves/`, or the folder `SIMS3_SAVES` names) back to the
  file it was loaded from; a new game takes a file name no other save has ("Goth - Sunset
  Valley (2).json"), so one household never writes over another's game. Each save goes to a
  temporary file first and keeps the one it replaces as `.json.bak`, and saves from older
  versions of the game still load.
- **Options**: Escape pauses with a game menu (resume, options, save, save as a new game (in a
  file of its own, never over another), change household, main menu, quit); the options set
  master, music, effects, voice and ambient levels, aging and life span (Short, Medium,
  Normal, Long and Epic, using the original stage-length scaling), free
  will, and the original per-preset elder mortality rates (reduced for Marathon Runners,
  with survival progress retained across saves). Other controls include
  shadows and the frame-rate counter, kept in `settings.json`.

## Parity status

Full parity is still a work in progress. Remaining milestones include the original-layout
complete object placement and routing compatibility; the rest of the expansions'
gameplay; and systematic side-by-side visual and interaction checks against the original.

## Controls

| Input | Action |
|---|---|
| Left-click Sim / object | Pie menu of interactions |
| Left-click ground | Go here |
| WASD / arrow keys (Shift = faster) | Pan |
| Q / E | Rotate |
| T / G | Tilt the camera up / down |
| Mouse wheel, Z / X, = / − | Zoom |
| Page Up / Page Down | View the floor above / below |
| Tab | Next Sim |
| C | Centre the camera on the selected Sim |
| Space | Pause |
| 1 / 2 / 3 | Game speed |
| F1 / F2 / F3 | Select Live / Buy / Build mode |
| B | Toggle Buy mode (, and . rotate, Delete sells; Esc cancels the tool, then leaves) |
| H / E / K in Buy or Build | Hand / eyedropper / sledgehammer |
| R in Buy or Build | Create a Style for an existing object; Enter applies, Esc cancels |
| Ctrl+Z / Ctrl+Y in Buy or Build | Undo / redo edits (Ctrl+Shift+Z also redoes) |
| R | Relationships panel |
| O | Opportunities panel |
| Esc | Game menu: pause, options, save, quit |
| Print Screen or F12 | Screenshot (into a Screenshots folder beside the saves, or `SIMS3_SCREENSHOTS`) |

## Layout

| Crate | Purpose |
|---|---|
| `s3pkg` | DBPF packages, RefPack, Resource.cfg install discovery |
| `s3formats` | Decoders: models, textures and the TXTC compositor, CAS, rigs and clips, worlds, lots |
| `s3bake` | The converter and the cache format (`s3bake --info <world>` describes a baked world, `--dump-sound <name> <dir>` extracts a baked sound) |
| `s3tool` | Inspection tools used while reverse-engineering formats |
| `game` | The game (`sims3`) |

Format notes are in `docs/formats/` (the interface's layouts in `ui.md`).

## Testing switches

`sims3 --world <name> --lot <id | house> --cam x,z,dist,yaw,pitch --hour <h> --speed <0-3>
--view-level <n> --do <interaction> --screenshot <png> --shot-delay <s> --exit-after-shot`,
and `--ui-flow <dir>` clicks through the menus saving a screenshot of each screen.
`SIMS3_PRESENT=novsync` (or `mailbox`, `fifo`) shows frames without waiting for the display (a
virtual display's slow refresh holds a vsynced game back), `FPS_LOG=1` logs the frame rate,
`SIMS3_SETTINGS=<file>` keeps the options elsewhere, `SIM_CAM=<distance>` keeps the camera on
the selected Sim, `JOB_HUNT=<days>` has them look for work on the computer.
`SPIRAL_TEST=once|both` sends the selected Sim by the nearest spiral staircase and (`both`) back.
`--do "Paint: Large Canvas"` paints on that canvas; `PAINTINGS=<level>` paints six (three into
the inventory, three hung on the nearest walls, the camera on them), `PAINTINGS=look` puts the
camera on a hung painting (`PAINTINGS=easel`: on the easel), `PAINTINGS_BUY=1` holds one up in Buy mode and `BUY_CLOSE_AT=<s>`
closes Buy mode then, logging the inventory. `DIVE=1` puts a diving board on the lot's pool.
`TOPICS=Birthday,Talk About Fire` gives every Sim those conversation topics (`Thank For
Cooking` about the selected Sim); `WEATHER=rain@30` has the rain begin half an hour in;
`QUEUE_LOG=<s>` also names what keeps an idle Sim's free will back.
`CHEAT=kiss` has the selected Sim, married to another of the household, kiss a neighbour in
front of their spouse (`again`: the spouse already feels betrayed; `timeout`: the time to make
it up runs out); the log reports `cheat test ... PASS`. `--do Party` acquaints the selected
Sim with a few of the town first and calls round; with `--speed` the party planner answers
itself (a house party, or `PARTY=wedding`, `birthday` or `funeral`). `PARTY_MARRY=1` has the
engaged couple marry once the fiancé(e) arrives, and `PARTY_BIRTHDAY=1` gives the host their
birthday once the party has begun.

`PRESS_KEY=F2@5;F3@7;F1@9` presses a sequence of keys at the given seconds;
`UI_CLICK=05b706c0@6;05b706d0@7` clicks visible original-layout controls (hex control ids).
Build/Buy input scripts and their regression probes count seconds from entering Live Mode;
loading and cache conversion time do not consume their scheduled delays.
`OBJ_STYLE=1` with `PRESS_KEY=F2@5` and `BUY_PICK=0@6` renders a custom furniture design,
checks its cached recipe, and samples the placed object to verify editable preset/channel
restoration. Capture after 32 seconds.
`GIVE=Tomato/3*2` with `EAT=check` verifies a produce item is consumed before eating
finishes, then cancels the action and checks that the snack stays consumed. Run at speed 1
and capture after 22 seconds; the log reports `inventory eating PASS`.
`HALF_MEAL_TEST=1` creates a platter and individual plate using an original recipe, reduces
the platter to four servings and advances eating past the half-eaten threshold, then verifies
both full meshes are replaced by half-depleted meshes exactly once. Capture after
12 seconds; the log reports `half platter PASS`.
Run that probe with `--save-at 9` and an isolated `SIMS3_SAVES` directory, then use
`HALF_MEAL_TEST=restore --load 0` (the variable set in the environment) to check restored
servings and half-depleted geometry, plus a pizza's source model and remaining slices;
the log reports `saved platter PASS`.
`MEAL_BUDGET_TEST=1` checks cooking and birthday-cake requests with an empty household
budget: neither may create food or debt. Capture after 12 seconds for `meal budget PASS`.
`CLICK_AT=1000,450@8` clicks at window-relative coordinates (`CURSOR_AT` moves without clicking).
`NOTE=<words>@<s>|<words>@<s>` gives notices then; `LESSON_ANSWER=yes|later|never` opens the
notices' panel at the first lesson's note and answers it (use `SIMS3_SETTINGS` with a copy of
the settings, as an answer is kept).
`BUY_HISTORY_TEST=1` verifies selling, undoing and redoing furniture transactions in the running
game. Use `BUY_HISTORY_TEST=buttons` with `UI_CLICK=05ac150d@7;05ac150e@8;05ac150d@9` to verify
the HUD controls, or `BUY_HISTORY_TEST=keys` with `PRESS_KEY=F2@5;Ctrl+Z@7;Ctrl+Y@8;Ctrl+Z@9`
to verify keyboard shortcuts. Both check funds, save records, identity, upgrades and breakage.
`BUY_DESIGN_TEST=apply` verifies in-place design changes and undo/redo;
`BUY_DESIGN_TEST=cancel` verifies cancellation (`preview` leaves the editor open for screenshots).
`BUILD_NAV_TEST=1` with `PRESS_KEY=F3@5` and
`UI_CLICK=1002@6;302@7;06e89130@8;1013@9;06e89130@10;1003@11;8ffffa04@12;8feffa03@13`
verifies original Build navigation and mode switching; capture after 15 seconds.
`BUILD_HISTORY_TEST=room`, `pool`, `foundation`, `basement`, `demolish`, `terrain` or `sculpt`, with `PRESS_KEY=F3@5`
and `--view-level 1`, performs a real drag then clicks the original Undo/Redo buttons. It checks
building data, furniture identity, funds, save records, terrain heights and paint-map pixels;
capture after 11 seconds.
`BUILD_HISTORY_TEST=floor` and `floor-room` additionally verify single-tile and Shift-room
covering, including undo/redo through the original Build buttons.
These covering probes also verify that hover quotes match the charge and previews leave saves
and funds untouched. `BUILD_HISTORY_TEST=floor-poor` checks rejection with insufficient funds.
`BUILD_HISTORY_TEST=wall` and `wall-room` cover single-side and Shift-room wallpaper selection,
quoted charges, zero-cost repeated designs, and exact undo/redo through the original controls.
`WALL_SNAP_TEST=1` checks both sides of the loaded lot's axis-aligned and diagonal walls for correct placement
height, half-tile offset and facing, plus occupied versus self-excluded opening slots;
capture after 9 seconds.
`BUILD_HISTORY_TEST=pave` checks laying new outdoor flooring and reversing it; paving follows
the current terrain (including sculpted slopes), respects pools and lot bounds, and saves its heights.
`BUILD_CATALOG_TEST=1`, with `PRESS_KEY=F3@5` and `UI_CLICK=1012@6` (floor) or `1003@6`
(wallpaper), checks native catalogue expansion, scrollbar movement, pattern selection, surface/
room tools, material-category/All filtering and hidden Live panels. Capture after 12 seconds.
`BUY_MOVE_TEST=move` or `cancel` checks that a piece of furniture keeps its identity, upgrades
and breakage after a scripted placement or cancellation.
`s3tool uiwindow <layout>` inspects a baked window tree; `s3tool uilayout <UI.package> <layout>`
prints its source XML, and `s3tool uibuy` lists the catalogue's categories and object counts.
