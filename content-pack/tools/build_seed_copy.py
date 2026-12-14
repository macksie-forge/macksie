#!/usr/bin/env python3
"""Plaza seed topics and Tally Daily Questions — original seed copy written
for this pack. Ordinary topics and light questions: no people, no quotes,
no engagement numbers. Daily Questions run 57 days from START.
  python3 -I build_seed_copy.py <pack-dir>
"""
import datetime, json, os, sys
START = datetime.date(2026, 12, 15)
TODAY = datetime.date.today().isoformat()
RULES = "Be kind, stay on the topic, and say where you got a claim from. No ads, no spam."

PLAZA = [
 ("What are you reading right now?", "Books, articles, manuals, anything with words. Say what it is and whether you'd pass it on."),
 ("What did you cook this week?", "Share a meal, a mistake, or a trick that worked."),
 ("Teach us one small skill", "Something you can explain in a few lines: a knot, a spreadsheet formula, a way to sharpen a knife."),
 ("Best walk near you", "Describe a route worth walking and when it is at its best."),
 ("What is growing on your windowsill or in your yard?", "Plants, herbs, vegetables, and what has gone wrong."),
 ("Fixing things instead of replacing them", "Repairs you managed, repairs you failed, and tools worth owning."),
 ("Open-source tools you actually use", "Name the project, what you use it for, and what it replaced for you."),
 ("Old films and silent movies", "Which public-domain film would you show a stranger first, and why?"),
 ("Music with no words", "Instrumental pieces for working, walking, or falling asleep."),
 ("Learning a language as an adult", "What worked, what did not, and how long it took."),
 ("Questions about money, in plain words", "Budgets, saving, and how-things-work questions. General discussion only; this is not advice."),
 ("Home network and privacy basics", "Routers, backups, passwords: ask and answer in plain words."),
 ("Local history near you", "A building, a street name, or a story that people nearby still tell."),
 ("Bicycles, buses, and getting around", "What works where you live and what does not."),
 ("Share a photo and its story", "One picture you took yourself, and what was happening. Photos of other people only with their say-so."),
 ("Mending, sewing, and making clothes", "Patterns, patches, and lessons learned."),
 ("What makes a good neighbour?", "Small things that made a difference to you, or that you did for someone else."),
 ("Stargazing and the night sky", "What you saw, what you used to see it, and what you want to find next."),
 ("Pets and what they taught you", "Stories, care questions, and things you wish you had known sooner."),
 ("Board games and card games", "Favourites for two, for a crowd, and for a rainy afternoon."),
 ("Writing: show us a paragraph", "Share a few lines you are proud of or stuck on, and ask for plain feedback."),
 ("Sleep, rest, and slowing down", "What helps you rest. General sharing only, not medical advice."),
 ("Weather and the seasons where you are", "What is it doing and what do people do about it?"),
 ("Free things worth knowing about", "Free tools, libraries, classes, and public-domain works. Say what the catch is, if any."),
 ("Kids' questions we could not answer", "The best 'why' you were ever asked. Answer one if you can."),
 ("Coffee, tea, and other small rituals", "How you make it, when you drink it, and what you changed."),
 ("Volunteering and mutual aid", "What you do, how someone else can start, and what to watch for."),
 ("Maps and getting lost", "A place you found by accident, or a map you still keep."),
 ("What would you put on a shelf for everyone?", "One free, legal book, film, or recording you would share, with where it can be found."),
 ("Introduce yourself, in your own words", "As much or as little as you like. A troll name is fine."),
]
POLLS = [
 ("Tea or coffee?", ["Tea", "Coffee", "Neither"]), ("Morning or night?", ["Morning", "Night"]),
 ("Which season do you like best?", ["Spring", "Summer", "Autumn", "Winter"]), ("Do you read paper books or screens more?", ["Paper", "Screens", "About equal"]),
 ("Cook at home or eat out?", ["Mostly home", "Mostly out", "Half and half"]), ("Walk, cycle, bus, or drive?", ["Walk", "Cycle", "Bus or train", "Drive"]),
 ("Cats, dogs, or neither?", ["Cats", "Dogs", "Both", "Neither"]), ("Sweet or savoury breakfast?", ["Sweet", "Savoury", "I skip it"]),
 ("Do you keep a paper diary or notebook?", ["Yes", "Sometimes", "No"]), ("Mountains, sea, or forest?", ["Mountains", "Sea", "Forest", "City"]),
 ("Silence or music while you work?", ["Silence", "Music", "Depends"]), ("Do you fix things before replacing them?", ["Always try", "Sometimes", "Rarely"]),
 ("Window seat or aisle?", ["Window", "Aisle"]), ("Do you plan trips or wing them?", ["Plan everything", "A rough plan", "Wing it"]),
 ("Which is the better snack?", ["Salty", "Sweet", "Fruit", "Cheese"]), ("Early bird or night owl?", ["Early bird", "Night owl", "Neither"]),
 ("Do you grow anything to eat?", ["Yes", "A few herbs", "No, but I'd like to"]), ("Which do you use most for notes?", ["Pen and paper", "Phone", "Computer", "My head"]),
 ("Hot or cold showers?", ["Hot", "Cold", "Lukewarm"]), ("How often do you call someone instead of texting?", ["Often", "Sometimes", "Almost never"]),
 ("Do you read the last page first?", ["Never", "Sometimes", "Always"]), ("Pick a board game night", ["Chess or checkers", "Cards", "A long strategy game", "Something silly"]),
 ("Do you use a library card?", ["Yes, often", "Sometimes", "Not yet"]), ("Which sound do you like best?", ["Rain", "Waves", "Wind in trees", "A crackling fire"]),
 ("Window open or closed at night?", ["Open", "Closed", "Cracked"]), ("Do you back up your photos?", ["Yes, regularly", "Sometimes", "No"]),
 ("Favourite way to learn something new?", ["A book", "A video", "Someone showing me", "Trial and error"]), ("Pen, pencil, or keyboard?", ["Pen", "Pencil", "Keyboard"]),
 ("How do you like your eggs?", ["Fried", "Scrambled", "Boiled", "Poached", "Not at all"]), ("Do you say hello to strangers on a walk?", ["Always", "Sometimes", "Rarely"]),
 ("Do you have a favourite old film?", ["Silent", "Black and white talkie", "Colour classic", "I don't watch old films"]), ("Which do you prefer?", ["A long phone call", "A short text", "A letter", "Seeing them in person"]),
 ("Do you sing when nobody is listening?", ["Yes", "Sometimes", "No"]), ("What do you do first on a day off?", ["Sleep in", "Go outside", "Tidy up", "Make something"]),
 ("City, town, or countryside?", ["City", "Town", "Countryside"]), ("Do you read the instructions?", ["First", "When stuck", "Never"]),
 ("Which is harder to start?", ["Exercise", "Cleaning", "Writing", "Calling someone back"]), ("Bread: baked or bought?", ["Baked", "Bought", "Both"]),
 ("Which do you collect, if any?", ["Books", "Records or music", "Plants", "Nothing"]), ("Is a hobby better alone or with others?", ["Alone", "With others", "Both"]),
 ("How do you get your news?", ["Radio", "Websites", "Friends", "I mostly don't"]), ("Do you like surprises?", ["Love them", "Small ones", "Prefer to know"]),
 ("Favourite time to be outside?", ["Dawn", "Midday", "Dusk", "After dark"]), ("Which would you learn first?", ["An instrument", "A language", "A craft", "A sport"]),
 ("Do you know your neighbours' names?", ["All of them", "Some", "None"]), ("Spicy food?", ["Bring it on", "Mild please", "A little"]),
 ("Do you use a shopping list?", ["Always", "Sometimes", "Never"]), ("Where do you do your best thinking?", ["Walking", "In the shower", "At a desk", "In bed"]),
 ("Fiction or non-fiction?", ["Fiction", "Non-fiction", "Both equally"]), ("Do you repair or mend clothes?", ["Yes", "Sometimes", "No"]),
 ("What matters most in a good meal?", ["The food", "The company", "The place", "The leftovers"]), ("Handwritten thank-you notes?", ["Yes", "Sometimes", "Never"]),
 ("Do you stretch in the morning?", ["Yes", "Sometimes", "No"]), ("Which would you give up for a week?", ["Coffee or tea", "Sweets", "Screens", "Music"]),
 ("Which do you trust for directions?", ["A paper map", "A phone", "Asking someone", "My sense of direction"]), ("What is the best day of the week?", ["Friday", "Saturday", "Sunday", "Monday"]),
 ("Do you like to be told a spoiler?", ["Never", "Don't mind", "Yes, tell me"]),
]
assert len(POLLS) >= 45, len(POLLS)
pack = sys.argv[1]
os.makedirs(os.path.join(pack, "plaza"), exist_ok=True); os.makedirs(os.path.join(pack, "tally"), exist_ok=True)
plaza = [{"id": f"topic-{i+1:02d}", "name": n, "rules": RULES + " " + d, "license": "Original seed copy, written for this pack and released CC0 1.0",
          "license_basis": "Written for this pack by its builder; no outside text", "source_url": None, "checked": TODAY, "file": None}
         for i, (n, d) in enumerate(PLAZA)]
tally = []
for i, (q, ch) in enumerate(POLLS):
    day = START + datetime.timedelta(days=i)
    tally.append({"id": f"daily-{day.isoformat()}", "date": day.isoformat(), "poll": {"question": q, "kind": "pick_one", "choices": [{"label": c} for c in ch]},
                  "license": "Original seed copy, released CC0 1.0", "license_basis": "Written for this pack by its builder; no outside text", "source_url": None, "checked": TODAY, "file": None})
for room, items, note in (("plaza", plaza, "Topics for the Plaza, posted by Muse under the house's own signature. No people, no counts."),
                          ("tally", tally, "One Daily Question per date. The road posts only for 'today' and only by a founding account, so each must be posted on its date.")):
    with open(os.path.join(pack, room, "manifest.json"), "w") as f:
        json.dump({"room": room, "built": TODAY, "note": note, "items": items, "left_out": []}, f, indent=1, ensure_ascii=False); f.write("\n")
print(len(plaza), "plaza topics,", len(tally), "daily questions", tally[0]["date"], "to", tally[-1]["date"])
