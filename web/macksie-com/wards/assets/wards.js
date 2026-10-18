(() => {
  const wardRows = [
    ['manor','Manor','⌂','#8be4c5','Your home, at the center of your own internet.','A place to see your identity, devices, and the rooms of your personal computer.','Your space begins here.','Open your home','Home overview','A calm overview of the things that make your Macksie yours.'],
    ['plaza','Plaza','◈','#e4a7ff','A public square with room for real conversation.','Follow topics, find thoughtful voices, and join conversations that belong to the people in them.','The square is open.','Join the conversation','Today in the square','A public conversation shaped by people, not a hidden ranking system.'],
    ['herald','Herald','✳','#f1c56c','A home for writing worth staying with.','Read independent dispatches, essays, field notes, and letters from people writing in their own names.','Read at your own pace.','Explore the latest','From the journal','Long-form work, published under the author’s own identity.'],
    ['portrait','Portrait','◉','#e9a1b3','People are more than a profile card.','A living portrait of the work, places, images, and stories a person chooses to share.','A little more personal.','Browse the gallery','People & moments','The public face people choose to share with the world.'],
    ['vault','Vault','▤','#78c6ec','A place for the things you want to keep.','A quiet, familiar home for documents, photographs, and the files that make up a life.','Keep what matters close.','Browse your files','Your files, in their place','A private library for the work and memories you choose to keep.'],
    ['sanctuary','Sanctuary','❋','#9fe3a6','Make a quieter corner of the internet.','A personal view shaped around what helps you feel welcome, curious, and at ease.','A kinder way to keep up.','Find your quiet','A gentler corner','Your reading space, shaped by your own boundaries.'],
    ['beacon','Beacon','⌁','#9fd3ff','Find your people, even when the path is quiet.','A map of nearby communities and trusted connections, built for the moments when the usual internet goes away.','A signal close to home.','See the neighborhood','Within reach','People and places that are part of your nearby world.'],
    ['harp','Harp','♫','#d2a7ff','Music feels closer when it belongs to people.','Explore records, sessions, and shows shared by the artists and listeners who care about them.','Listen with intention.','Browse the listening room','Now playing','A small listening room for music and the people behind it.'],
    ['ivy','Ivy','▶','#98d7be','Video that moves at the viewer’s pace.','A considered shelf of short films, studio notes, and clips, without an endless autoplay tunnel.','Press play when you’re ready.','See what’s playing','Selected screenings','Watch a clip, stay for the story, then choose what comes next.'],
    ['treasury','Treasury','◇','#e7c078','A clearer way to support the work you value.','Meet the people behind a project and see the terms they choose to share with their audience.','The terms stay in the open.','View creator pages','Made by people','A creator’s work and their own words about how to support it.'],
    ['patronage','Patronage','✳','#f0a8c2','Help a good idea make it into the world.','Follow projects from first sketch to finished work and see what supporters make possible.','Small support adds up.','Explore projects','Projects in motion','A glimpse at the ideas people are gathering around.'],
    ['faire','Faire','⌂','#f1bd8c','A marketplace with a human scale.','Find thoughtful goods made by independent creators, makers, and small neighborhood shops.','Meet the maker.','Browse the stalls','Made with care','Objects with a person, a practice, and a story behind them.'],
    ['guild','Guild','⬡','#a8c3ff','Good work gets better when people build together.','A shared workshop for teams to plan, make, and keep their work connected to the people doing it.','Make something together.','Visit the workshop','The shared workbench','Projects, notes, and next steps for a group of people.'],
    ['melee','Melee','⚔','#f19881','Play together. Let skill tell the story.','A gathering place for local game nights, friendly rivalries, and matches remembered by the players.','The next round is yours.','Enter the arena','Tonight’s matches','A friendly bracket and a reason to bring your people together.'],
    ['sentinel','Sentinel','⬟','#f19b86','Know what is happening around your account.','A clear, private place to see security events, review access, and understand what needs your attention.','Your safety, in view.','Review the overview','Account watch','A transparent overview of access and activity around your identity.'],
    ['chronicle','Chronicle','◷','#dcc394','Keep the moments you’ll want to find again.','A personal timeline of notes, milestones, and memories, collected in a way that stays yours.','Time, gathered gently.','Open the timeline','A life in moments','Memory is made of small things, kept with care.'],
    ['forge','Forge','✺','#b7a7ff','A workshop for shaping what Macksie can become.','Explore useful extensions, themes, and ideas made by people building on the Macksie world.','Build a room of your own.','Explore the workshop','Made for the Keep','A growing directory of tools, themes, and experiments.'],
    ['court','Court','⚖','#e9d187','Make decisions in the open, with care.','A place for proposals, evidence, and thoughtful review when a community needs to make a choice.','A fair process takes time.','See the docket','On the record','Questions and decisions, gathered in one reviewable place.']
  ];
  const WARDS = Object.fromEntries(wardRows.map(([slug,name,icon,color,headline,description,motto,cta,section,sectionCopy]) => [slug,{slug,name,icon,color,headline,description,motto,cta,section,sectionCopy}]));
  const sampleContent = {
    manor:[['Today, made a little clearer','The things you care about, gathered in one calm place.','Your home','⌂','3 min'],['Everything has a room','A quick path from your front door to the work you came to do.','A tour','↗','5 min'],['Keep your own keys','Your identity stays connected to you as your devices change.','Your identity','◈','4 min']],
    plaza:[['The joy of fixing the small things','A neighborhood thread about repair cafés, shared tools, and learning as you go.','Common Ground','↗','18 replies'],['What are you reading this week?','A few people brought their current book and the sentence they keep thinking about.','Open Books','▤','32 replies'],['A tiny garden on a fire escape','Three pots, one very determined tomato, and some good advice from neighbors.','Growing Things','❋','9 replies']],
    herald:[['A field guide to noticing','On paying attention to the small, local details that make a place feel like home.','Field Notes · 8 min read','✳','Today'],['The repair café on Alder Street','One folding table became a monthly gathering, then a library of borrowed tools.','Dispatches · 6 min read','⌂','Yesterday'],['Letters from the slow internet','What we gain when we leave a little space between a question and its answer.','Essays · 11 min read','◷','Oct 14']],
    portrait:[['The people who keep the lights on','A small portrait series about the care behind everyday places.','Stories','◉','12 photos'],['Midsummer, after the rain','A walk home through the neighborhood just as the clouds opened.','Photo journal','☼','8 photos'],['An archive of ordinary things','Postcards, handwritten recipes, and objects carrying a family story.','Collections','▧','5 albums']],
    vault:[['The Home archive','Family photographs, scanned letters, and the small records worth keeping.','Collection · 128 items','▧','Updated today'],['Studio notebook','Current sketches, drafts, and reference boards for ongoing work.','Collection · 34 items','▤','Updated yesterday'],['A place for the finished work','Final exports and source files, gathered by project and date.','Collection · 62 items','◇','Updated Oct 12']],
    sanctuary:[['A pause before the day begins','A short list of kind things people noticed this morning.','Small joys','☼','6 notes'],['A question with room to breathe','What is one thing you learned slowly, and what helped it click?','Open questions','◷','12 replies'],['The good news shelf','Local wins, useful links, and progress worth celebrating.','Good news','✳','8 notes']],
    beacon:[['Tool library · 0.4 mi','Borrow a drill, lend a hand, or find someone who knows how to use both.','Shared place','⌂','Open today'],['Sunday walking group · 0.8 mi','An easy-paced loop by the river. New faces are always welcome.','Gathering','⌁','Sun · 9:30'],['Northside repair table · 1.2 mi','Bring a small broken thing and see if it can be fixed together.','Community','⚙','Sat · 11:00']],
    harp:[['Soft corners','A warm, close-mic collection for slow mornings and long train rides.','Mira Sol · 9 tracks','♫','34 min'],['Under the viaduct','A live room recording with the city moving quietly in the background.','The North Window · Session','◉','22 min'],['A listener’s notebook','A conversation about making records with the people who will hear them.','Studio Letters · Episode 18','▤','41 min']],
    ivy:[['Three minutes by the lake','A quiet morning, a borrowed camera, and a heron that did not mind the audience.','Nico Vale · Short film','▶','03:12'],['How the mural found its colors','Behind the scenes with the artists who painted the library’s new north wall.','Open Studio · Making-of','◉','06:48'],['Postcards from winter','A tiny film about warm rooms, cold walks, and getting home before dark.','Slow Frame · Short film','☼','02:36']],
    treasury:[['The North Window — new record','Independent music · Album release','Work by four musicians, recorded live in one room.','♫','Suggested 12 sats'],['Mira’s community print','Small-run risograph · 2 colors','Each print is numbered by hand and ships from the studio.','▧','Pay what feels right'],['Alder Street Tool Library','Community project · Monthly','Help keep shared tools repaired, labeled, and ready to borrow.','⚙','Monthly support']],
    patronage:[['A listening room for everyone','Goal · Community music space','A neighborhood room for rehearsals, recordings, and Sunday listening sessions.','♫','68% gathered'],['Print the field guide','Goal · Independent publishing','A pocket-sized guide to the plants growing in our city blocks.','▤','42% gathered'],['Keep the repair table open','Goal · Shared neighborhood tools','New parts, patient volunteers, and a warm place to fix what can be fixed.','⚙','81% gathered']],
    faire:[['Riverside clay cup','Objects by Ada Moreno','Wheel-thrown stoneware · A small daily ritual.','◌','$28'],['Folded linen notebook','Paper by Jun Park','Handbound pages, printed cover, made in short batches.','▤','$18'],['Window garden starter','Things by Small Acre','Three seed packets, markers, and a fold-out growing guide.','❋','$22']],
    guild:[['Community print fair','A small market for independent artists and presses.','6 people · 4 open tasks','✳','Active'],['The shared garden map','A living guide to public beds, water taps, and harvest days.','11 people · 2 open tasks','❋','Active'],['Neighborhood oral history','Collecting the stories people want their block to remember.','8 people · 7 open tasks','◉','In progress']],
    melee:[['Rooftop Circuit','Friendly double-elimination · 8 players','The Northside crew is back for another low-stakes bracket.','⚔','Starts 7:30'],['Sunday Co-op','Open lobby · Bring a friend','A relaxed afternoon for co-op games and new player guides.','◈','Starts Sun'],['Winter Cup archive','Community bracket · Completed','A match-by-match record with player notes and final results.','♜','12 matches']],
    sentinel:[['New device joined your home','Android phone · This device','A new device was paired with this identity. Check that you recognize it.','▣','2 hours ago'],['Album access reviewed','Family album · Your choice','You reviewed who can see this shared collection.','◉','Yesterday'],['Backup status','Personal archive · Up to date','The latest local backup check completed successfully.','▤','Oct 14']],
    chronicle:[['The first pot on the windowsill','You brought home a small basil plant and put it where the afternoon light lands.','Home · 9:12 AM','❋','Today'],['A note from the station','“The good things take the time they take.” Written while waiting for the 8:10.','Pocket note · 8:04 AM','✎','Yesterday'],['A table full of old photos','An afternoon sorting photographs with names and dates written on the back.','Family · 3:40 PM','▧','Oct 12']],
    forge:[['Soft Signal · theme','A quieter palette with clear contrast and comfortable spacing.','Theme · Community','◐','v0.8'],['Pocket Lantern · tool','A tiny desktop timer for focused sessions and real breaks.','Utility · Preview','◷','v0.3'],['Open Shelf · idea','A shared catalog format for projects that want to travel.','Proposal · In discussion','▤','Design']],
    court:[['Proposal 014 · Shared room hours','A proposal to reserve two weekly evenings for open community events.','Open for comments','◷','Closes in 4 days'],['Appeal · Tool library listing','A request to review a decision and the evidence behind it.','Under review','▤','Updated today'],['Decision record · Riverside garden','A summary of the question, responses, and decision reached.','Published record','◈','Oct 10']]
  };
  const ward = chooseWard();
  const root = document.getElementById('app');
  let toastTimer;
  let activeFilter = 'All';
  let searchTerm = '';
  let items = (sampleContent[ward.slug] || []).map((x,i)=>({title:x[0],description:x[1],tag:x[2],icon:x[3],meta:x[4],index:i}));

  function chooseWard(){
    const host=location.hostname.toLowerCase();
    const sub=host.endsWith('.macksie.com')?host.slice(0,-'.macksie.com'.length):'';
    const path=location.pathname.match(/\/wards\/([a-z-]+)(?:\/|$)/i);
    const slug=Object.prototype.hasOwnProperty.call(WARDS,sub)?sub:(path&&WARDS[path[1]]?path[1]:null);
    return WARDS[slug||'manor'];
  }
  function escapeHtml(s){return String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]))}
  function urlFor(slug){
    const host=location.hostname.toLowerCase();
    if(host==='macksie.com'||host==='www.macksie.com'||host==='localhost'||/^127\./.test(host)) return `/wards/${slug}/`;
    return `https://${slug}.macksie.com/`;
  }
  function nav(){return wardRows.map(([slug,name,icon])=>`<a class="ward-link ${slug===ward.slug?'active':''}" href="${urlFor(slug)}" ${slug===ward.slug?'aria-current="page"':''}><span class="ward-icon">${icon}</span>${name}</a>`).join('')}
  function switcher(){return wardRows.map(([slug,name,icon])=>`<a class="switch-link ${slug===ward.slug?'active':''}" href="${urlFor(slug)}"><span>${icon}</span>${name}</a>`).join('')}
  function articleCards(){
    const filtered=items.filter(item=>{
      const matchesSearch=`${item.title} ${item.description} ${item.tag}`.toLowerCase().includes(searchTerm);
      const matchesFilter=activeFilter==='All'||item.tag.toLowerCase().includes(activeFilter.toLowerCase())||((activeFilter==='Recent'||activeFilter==='Latest')&&item.index===0)||(activeFilter==='Popular'&&item.index>0);
      return matchesSearch&&matchesFilter;
    });
    if(!filtered.length)return '<div class="empty">Nothing in this view yet. Try another search or filter.</div>';
    return filtered.map(item=>`<article class="story-card"><div class="story-art">${item.icon}</div><div class="story-body"><span class="story-label">${escapeHtml(item.tag)}</span><h3><a href="#" data-open="${item.index}">${escapeHtml(item.title)}</a></h3><p>${escapeHtml(item.description)}</p><div class="story-foot"><span>${escapeHtml(item.meta)}</span><span>·</span><button data-open="${item.index}">${ward.slug==='herald'?'Read story':ward.slug==='vault'?'Open collection':ward.slug==='faire'?'View maker':ward.slug==='ivy'?'Watch preview':'Explore'} →</button><button data-save="${item.index}">♡ Save</button></div></div></article>`).join('');
  }
  function contentPanel(){
    const type=ward.slug;
    const filters=filterLabels(type);
    return `<section class="panel"><div class="panel-heading"><div><span class="section-kicker">${escapeHtml(ward.section)}</span><h2>${escapeHtml(ward.sectionCopy)}</h2></div><button class="button icon" data-action="new">＋ <span class="sr">Create</span></button></div><div class="toolbar"><input class="search" id="search" type="search" placeholder="Search ${searchPlaceholder(type)}" aria-label="Search ${escapeHtml(ward.name)}" value="${escapeHtml(searchTerm)}">${filters.map((label,i)=>`<button class="chip ${activeFilter===label?'active':''}" data-filter="${escapeHtml(label)}">${escapeHtml(label)}</button>`).join('')}</div><div class="story-list" id="story-list">${articleCards()}</div></section>`;
  }
  function filterLabels(type){
    if(type==='herald')return ['All','Dispatches','Essays'];
    if(type==='vault')return ['All','Collection','Updated'];
    if(type==='plaza')return ['All','Common Ground','Open Books'];
    if(type==='ivy')return ['All','Short film','Making-of'];
    if(type==='faire')return ['All','Objects','Paper'];
    if(type==='harp')return ['All','Album','Session'];
    if(type==='court')return ['All','Open','Review'];
    return ['All','Recent','Popular'];
  }
  function searchPlaceholder(type){return ({herald:'stories',vault:'files and folders',plaza:'topics and posts',ivy:'films',portrait:'people and albums',harp:'music and shows',faire:'goods and makers',chronicle:'moments',guild:'projects'})[type]||'this space'}
  function sidePanels(){
    const configs={
      manor:{title:'Your day',rows:[['◷','A little more focus','3 things to pick up'],['◈','Your people','2 updates'],['▤','Recently kept','6 items']]},
      plaza:{title:'Topics to wander into',rows:[['❋','Common Ground','A place to share the useful'],['▤','Open Books','Stories worth passing on'],['☼','Growing Things','Gardeners & curious minds']]},
      herald:{title:'A note from the desk',rows:[['✳','Independent voices','Writers publish under their own identity'],['◷','Read later','Keep a list for a quieter moment'],['▤','In the archive','Every story has a home']]},
      portrait:{title:'A few people to meet',rows:[['AM','Ada Moreno','Ceramic artist · Riverside'],['JP','Jun Park','Bookbinder · Northside'],['NV','Nico Vale','Photographer · Lakeshore']]},
      vault:{title:'Your library',rows:[['▧','Family archive','128 items · 4 collections'],['✎','Studio notebook','34 items · 3 collections'],['◇','Finished work','62 items · 8 collections']]},
      sanctuary:{title:'Your chosen pace',rows:[['☼','Small joys','A little good in the day'],['❋','Thoughtful topics','Spaces you chose to follow'],['◷','Time well spent','No endless scroll required']]},
      beacon:{title:'Nearby signals',rows:[['●','3 communities','Shared with this neighborhood'],['⌂','2 open places','Local gatherings this week'],['↗','Last signal','A few minutes ago']]},
      harp:{title:'Listening queue',rows:[['♫','Soft corners','Mira Sol · 03:42'],['◉','Under the viaduct','The North Window · 06:08'],['▤','Studio Letters','Episode 18 · 41 min']]},
      ivy:{title:'Up next',rows:[['▶','Quiet stories','Short films under five minutes'],['◉','Open Studio','Artists showing how it’s made'],['☼','Made nearby','Films from people in your region']]},
      treasury:{title:'Ways to take part',rows:[['◇','One-time support','A direct thank-you for the work'],['◷','Monthly support','Help good work keep going'],['▤','Clear terms','Creators set their own terms']]},
      patronage:{title:'How it works',rows:[['1','Meet the project','See the people and the plan'],['2','Choose your level','Support in a way that fits'],['3','Follow along','Get updates as it unfolds']]},
      faire:{title:'Explore the stalls',rows:[['◌','Ceramics','Small batch, made by hand'],['▤','Print & paper','Books, art, and notebooks'],['❋','Home & garden','Useful things with a story']]},
      guild:{title:'Your workshop',rows:[['✳','People','The folks building alongside you'],['▤','Shared notes','Decisions and useful context'],['◷','Next steps','Small, owned pieces of work']]},
      melee:{title:'The bracket',rows:[['⚔','8 players','A friendly-size field'],['◷','7:30 PM','First match begins'],['◇','No stakes','Play for fun and bragging rights']]},
      sentinel:{title:'At a glance',rows:[['●','All clear','No urgent items'],['▣','2 devices','Your identity’s trusted devices'],['◷','Last review','Access checked yesterday']]},
      chronicle:{title:'On this day',rows:[['◷','A year ago','A day worth remembering'],['▧','3 photos','From the family archive'],['✎','One note','Words you left for yourself']]},
      forge:{title:'Workshop shelves',rows:[['◐','Themes','Make the space feel like yours'],['◷','Small tools','Focused, useful helpers'],['◈','Ideas','Plans shared in the open']]},
      court:{title:'The process',rows:[['01','Read the record','Start with the question and context'],['02','Add your voice','Comment while the window is open'],['03','Review the outcome','See the decision and reasoning']]}
    };
    const config=configs[ward.slug]||configs.manor;
    const rows=config.rows.map(([icon,title,sub])=>`<div class="row"><span class="row-icon">${icon}</span><span class="row-copy"><strong>${escapeHtml(title)}</strong><small>${escapeHtml(sub)}</small></span><span class="row-value">↗</span></div>`).join('');
    return `<aside class="secondary-column"><section class="panel"><div class="panel-heading"><div><h2>${escapeHtml(config.title)}</h2></div><a class="text-link" href="#" data-action="details">See all</a></div><div class="row-list">${rows}</div></section>${secondCard()}</aside>`;
  }
  function secondCard(){
    const configs={
      manor:['Ready when you are','Your home keeps the next step easy to find.','◈','Look around'],
      plaza:['Your voice belongs','Follow a topic or start a conversation of your own.','✳','Find a topic'],
      herald:['A good story travels','Subscribe to a writer’s public letters and read the next one here.','✉','Follow a writer'],
      portrait:['Stories, with permission','People choose what they share and where it appears.','◉','How sharing works'],
      vault:['Private by default','Only things you choose to share appear in public views.','▤','Privacy details'],
      sanctuary:['Your rules, your view','Your personal filters do not remove the original post.','❋','Set your pace'],
      beacon:['A signal isn’t a spotlight','Nearby presence is shared by choice and can be switched off.','⌁','About privacy'],
      harp:['Made by people','Find the artist, the album, and the story behind the sound.','♫','Meet the artists'],
      ivy:['You are in control','Nothing starts playing until you choose it.','▶','Choose a film'],
      treasury:['Terms before support','Review the creator’s terms before you decide.','◇','Learn about terms'],
      patronage:['Support is a choice','A project’s plan and updates are visible before you take part.','✳','See the details'],
      faire:['From the maker’s hands','Explore the practice behind the object.','⌂','Meet the makers'],
      guild:['The work stays shared','See who owns each next step and what changed.','⬡','Open the board'],
      melee:['Play fair, play together','Matches belong to the people who showed up.','⚔','View the rules'],
      sentinel:['You stay in control','Review access and account activity in one place.','⬟','Review access'],
      chronicle:['Yours to keep','Your notes and timeline are private unless you share them.','◷','About your archive'],
      forge:['Care before install','Know what an extension can access before adding it.','✺','How extensions work'],
      court:['A process people can follow','Read the question, evidence, and outcome in one place.','⚖','Read the principles']
    };
    const [title,copy,icon,action]=configs[ward.slug];
    return `<section class="panel"><div class="cover">${icon}</div><span class="section-kicker">${escapeHtml(ward.motto)}</span><h2 style="font:650 14px var(--display);margin:8px 0">${escapeHtml(title)}</h2><p style="font-size:11px;color:var(--muted);margin-bottom:14px">${escapeHtml(copy)}</p><button class="button" data-action="details">${escapeHtml(action)} →</button></section>`;
  }
  function render(){
    document.documentElement.style.setProperty('--accent',ward.color);
    document.documentElement.style.setProperty('--accent-soft',`color-mix(in srgb,${ward.color} 11%,transparent)`);
    document.title=`${ward.name} — Macksie public preview`;
    root.innerHTML=`
      <header class="topbar"><a class="brand" href="${urlFor('manor')}" aria-label="Macksie home"><span class="brand-mark">m</span><span>MACKSIE<small>PERSONAL INTERNET</small></span></a><nav class="top-links" aria-label="Explore Macksie"><a href="https://macksie.com/wards/">The Wards</a><a href="https://macksie.com/story/">Our story</a><a href="https://git.macksie.com" target="_blank" rel="noopener">Open source ↗</a></nav><div class="top-actions"><button class="button subtle" data-action="about">About this preview</button><button class="button primary" data-action="join">Get updates <span>↗</span></button><button class="button icon mobile-menu" aria-label="Open Ward menu" data-action="menu">☰</button></div></header>
      <div class="layout"><aside class="rail"><div class="rail-label">THE MACKSIE WORLD</div><nav class="ward-nav" aria-label="The 18 Wards">${nav()}</nav><div class="rail-bottom"><span class="eyebrow">One home · 18 rooms</span><p>Each Ward has a purpose. Together, they make a personal internet.</p><a class="text-link" href="https://macksie.com/wards/">Meet all the Wards →</a></div></aside><main class="content">
        <section class="banner" data-glyph="${ward.icon}"><div class="banner-head"><div><div class="eyebrow"><i class="status-dot"></i> ${ward.name} <span>·</span> PUBLIC SPACE</div><h1>${escapeHtml(ward.headline)}</h1><p class="banner-copy">${escapeHtml(ward.description)}</p><div class="banner-actions"><button class="button primary" data-action="primary">${escapeHtml(ward.cta)} <span>↗</span></button>${ward.slug==='vault'?'<button class="button" data-action="upload">Add a local file</button>':''}<button class="button" data-action="about">How ${escapeHtml(ward.name)} works</button></div></div><div class="banner-meta"><div class="avatar-stack"><span class="avatar">AM</span><span class="avatar">JP</span><span class="avatar">NV</span></div><span>Open to everyone<br>no account needed</span></div></div><div class="preview-line"><span>Browse a public sample of ${escapeHtml(ward.name)}. Try the controls and explore the space.</span><span class="preview-pill">INTERACTIVE PREVIEW · SAMPLE CONTENT</span></div></section>
        <div class="main-grid"><div class="primary-column">${contentPanel()}</div>${sidePanels()}</div>
        <div class="section-kicker" style="margin:27px 0 10px">Find your next room</div><nav class="ward-switcher" aria-label="Explore another Ward">${switcher()}</nav>
        <footer class="mini-footer"><span>© 2026 Macksie Project · Your space. Your people. Your internet.</span><a href="https://macksie.com/wards/">About the Wards ↗</a></footer>
      </main></div><nav class="bottom-nav" aria-label="Quick navigation"><a class="active" href="${urlFor('manor')}"><span>⌂</span>Home</a><a href="${urlFor('plaza')}"><span>◈</span>Explore</a><a href="${urlFor('herald')}"><span>✳</span>Stories</a><a href="${urlFor('vault')}"><span>▤</span>Keep</a></nav><div class="toast" id="toast" role="status" aria-live="polite"></div>`;
    bind();
  }
  function bind(){
    root.querySelectorAll('[data-filter]').forEach(btn=>btn.addEventListener('click',()=>{activeFilter=btn.dataset.filter;root.querySelectorAll('[data-filter]').forEach(b=>b.classList.toggle('active',b===btn));refreshList()}));
    const search=root.querySelector('#search'); search.addEventListener('input',()=>{searchTerm=search.value.trim().toLowerCase();refreshList()});
    root.querySelectorAll('[data-action]').forEach(btn=>btn.addEventListener('click',()=>handleAction(btn.dataset.action)));
    root.querySelectorAll('[data-open]').forEach(btn=>btn.addEventListener('click',e=>{e.preventDefault();openItem(Number(btn.dataset.open))}));
    root.querySelectorAll('[data-save]').forEach(btn=>btn.addEventListener('click',()=>{btn.textContent=btn.textContent.includes('Saved')?'♡ Save':'♥ Saved';showToast('Saved to your preview reading list.')}));
  }
  function refreshList(){const list=root.querySelector('#story-list');if(list)list.innerHTML=articleCards();root.querySelectorAll('[data-open]').forEach(btn=>btn.addEventListener('click',e=>{e.preventDefault();openItem(Number(btn.dataset.open))}));root.querySelectorAll('[data-save]').forEach(btn=>btn.addEventListener('click',()=>{btn.textContent=btn.textContent.includes('Saved')?'♡ Save':'♥ Saved';showToast('Saved to your preview list.')}))}
  function handleAction(action){
    if(action==='menu'){
      const button=root.querySelector('.mobile-menu');
      const rail=root.querySelector('.rail');
      const open=rail.style.display==='block';
      rail.style.display=open?'none':'block';
      if(!open){rail.style.position='fixed';rail.style.zIndex='15';rail.style.background='#f5f3ed';rail.style.inset='62px auto 0 0';rail.style.padding='18px';rail.style.width='260px';}
      button.setAttribute('aria-expanded',String(!open));
      return;
    }
    if(action==='primary'){
      const first=items[0];
      if(first){openItem(first.index);return}
      modal(`${ward.cta}`,`<p>Welcome to ${escapeHtml(ward.name)}. This public preview lets you look around with sample content. An account is not needed to explore.</p>`);return;
    }
    if(action==='upload'){
      modal('Add a file to your Vault',`<p>Choose a file from your device to see how adding it would feel. The file stays on this device and is not uploaded or stored by Macksie.</p><label>Choose a file<input type="file" id="local-file"></label><button class="button primary" type="button" data-local-upload>Choose a file</button>`);
      root.querySelector('[data-local-upload]').addEventListener('click',()=>{const f=root.querySelector('#local-file').files[0];if(f){closeModal();showToast(`${f.name} is ready in this local preview.`)}else showToast('Choose a file from your device first.')});return;
    }
    if(action==='new'){
      const cfg={plaza:['Start a conversation','What would you like to put into the square?','Write a post'],herald:['Draft a story','Give a thought a little room.','Start a draft'],vault:['Create a collection','Give the things you keep a place.','Name this collection'],portrait:['Share a moment','A photo, a memory, or a small story.','Add a caption'],harp:['Add to the listening room','Tell people what they are about to hear.','Add a track'],guild:['Add a next step','Small, clear tasks help a group move.','Describe the task'],court:['Bring forward a question','Good decisions start with a clear question.','Describe the proposal'],chronicle:['Keep a note','Leave a thought for your future self.','Write a memory']};
      const c=cfg[ward.slug]||['Start something','Make a new space for an idea.','Add a title'];modal(c[0],`<p>${c[1]} This is a local preview; your entry will not be published.</p><form data-preview-form><label>Title<input required maxlength="100" placeholder="A few words"></label><label>Details<textarea placeholder="Add a little more context"></textarea></label><button class="button primary">${c[2]}</button></form>`);bindForm('Added to this local preview. It has not been published.');return;
    }
    if(action==='join'){modal('Keep up with Macksie',`<p>Occasional notes about the Wards, the work, and what is ready to explore.</p><form data-preview-form><label>Email address<input type="email" required placeholder="you@example.com"></label><button class="button primary">Get project updates</button></form><p style="font-size:10px">This is a visual preview. No email is sent.</p>`);bindForm('Thanks — the sign-up interaction worked in this preview.');return}
    if(action==='about'||action==='details'){
      modal(`${ward.name} · a room in Macksie`,`<p>${escapeHtml(ward.description)}</p><p>${escapeHtml(ward.sectionCopy)} Sample profiles, activity, and controls on this page are illustrative so anyone can explore the experience without signing in.</p><a class="button" href="https://macksie.com/wards/">See the Ward map ↗</a>`);return
    }
    showToast('This control is part of the interactive preview.');
  }
  function bindForm(message){const form=root.querySelector('[data-preview-form]');if(form)form.addEventListener('submit',e=>{e.preventDefault();closeModal();showToast(message)})}
  function openItem(index){const item=items.find(x=>x.index===index);if(!item)return;modal(item.title,`<div class="section-kicker">${escapeHtml(item.tag)}</div><p style="margin-top:14px">${escapeHtml(item.description)}</p><p>This is a sample ${ward.name} page. The complete experience would show the author, context, and choices for this item here.</p><div class="preview-line"><span>${escapeHtml(item.meta)}</span><span class="preview-pill">SAMPLE CONTENT</span></div><div style="display:flex;gap:8px;margin-top:18px"><button class="button primary" data-close-modal>Continue exploring</button><button class="button" data-share-item>Share</button></div>`);root.querySelector('[data-close-modal]').addEventListener('click',closeModal);root.querySelector('[data-share-item]').addEventListener('click',()=>{if(navigator.clipboard)navigator.clipboard.writeText(location.href).catch(()=>{});showToast('Preview link copied.');});}
  function modal(title,content){closeModal();const el=document.createElement('div');el.className='modal-backdrop';el.innerHTML=`<section class="modal" role="dialog" aria-modal="true" aria-label="${escapeHtml(title)}"><div class="modal-top"><div><div class="eyebrow">${escapeHtml(ward.name)} · PUBLIC PREVIEW</div><h2>${escapeHtml(title)}</h2></div><button class="modal-close" aria-label="Close">×</button></div>${content}</section>`;el.addEventListener('click',e=>{if(e.target===el)closeModal()});el.querySelector('.modal-close').addEventListener('click',closeModal);document.body.appendChild(el);el.querySelector('input,button,textarea')?.focus()}
  function closeModal(){document.querySelector('.modal-backdrop')?.remove()}
  function showToast(message){const el=document.getElementById('toast');if(!el)return;el.textContent=message;el.classList.add('show');clearTimeout(toastTimer);toastTimer=setTimeout(()=>el.classList.remove('show'),2600)}
  document.addEventListener('keydown',e=>{if(e.key==='Escape'){closeModal();const rail=root.querySelector('.rail');if(rail&&innerWidth<=820){rail.removeAttribute('style')}}});
  render();
})();
