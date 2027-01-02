// The radio in a web page: the firmware's own core, its screen and keys, what one hears, and the examples. page.html uses it, and so does the website (site/).
// A plain script without imports. build.sh puts it into the page; the website adds a line that exports what it needs.
//
// It expects say(text, values), which gives a sentence in the page's language with {values} filled in. The markup is radio.html, the looks are radio.css.

const CODE={star:10,hash:11,menu:12,exit:13,up:14,down:15,vfo:16,ab:17,band:18,side:19,torch:20};
// What the keys of a computer do.
const KEYBOARD={ArrowUp:'up',ArrowDown:'down',Escape:'exit',Backspace:'exit',Enter:'menu',b:'band',v:'vfo',a:'ab',s:'side',f:'torch','*':'star','#':'hash',' ':'ptt'};
const keyOf=e=>/^[0-9]$/.test(e.key)?e.key:KEYBOARD[e.key.length===1?e.key.toLowerCase():e.key];

// What people say. Who they are comes from the radio, in the order of the kinds in page/src/lib.rs.
const HAMS=[say("Good evening, this is the net. Any check-ins?"),say("You're a little scratchy today. Try the other antenna."),say("Just driving home. Nice signal from the hill."),
 say("Storm's coming in from the west, everybody."),say("Thanks for the chat. Have a good one."),say("Anybody around this afternoon?")];
const VOICES=[null,
 [say("Somebody's family"),[say("Are you at the lake already?"),say("Mom, can we have pizza tonight?"),say("We're by the red tent. Where are you?"),say("Found the trail. Come on up!"),
  say("Last one to the truck buys ice cream."),say("Stay where I can see you, okay?"),say("Copy that. Ten minutes."),say("The dog is with me, don't worry.")]],
 [say("Hams on the repeater"),HAMS],
 [say("Tower"),[say("Cleared to land, runway two two."),say("Hold short, traffic on final."),say("Wind one niner zero at eight, cleared for takeoff."),say("Welcome back. Taxi to the ramp.")]],
 [say("A pilot"),[say("Turning left base, runway three six."),say("Any traffic in the area, please say so."),say("Clear of the runway.")]],
 [say("Approach control"),[say("Descend and maintain four thousand."),say("Turn right, heading zero niner zero."),say("Contact the tower now. Good day.")]],
 [say("Airport weather"),[say("Wind calm. Visibility one zero. Sky clear."),say("Temperature two, dew point minus four."),say("Altimeter three zero one two.")]],
 [say("Ground control"),[say("Taxi via alpha, hold short of runway two two."),say("Give way to the fuel truck.")]],
 [say("Weather radio"),[say("Tonight: mostly clear, low around 24."),say("Tomorrow: a chance of snow, mainly after noon."),say("West wind 10 to 15 miles an hour."),
  say("Here is the forecast for the city and the suburbs.")]],
 [say("A boat"),[say("Marina, this is the sailboat at the pier. Got a slip for tonight?"),say("Radio check, please."),say("Coming in slowly, port side.")]],
 [say("Your friend"),[say("Testing, testing. Can you hear me?")]],
 [say("Somebody at work"),[say("Truck three, you're next at the dock."),say("Can you bring the ladder to the back?"),say("Table nine is ready."),say("The elevator's stuck again on two."),
  say("Copy, on my way.")]],
 [say("A train"),[say("Clear signal, main track."),say("Detector: no defects, no defects."),say("Ready to depart, over.")]],
 [say("An FM station"),[say("♪ Drums, a piano, and a trumpet that's in no hurry."),say("♪ A slow song about a long road."),say("And now the traffic: it's slow."),
  say("♪ Two guitars, and everybody sings along."),say("That was number three. Number two is next."),say("♪ A choir, far away, getting closer."),say("It's ten past, and here's the news.")]],
 [say("Weather radio, a warning"),[say("Beeeeeeep. A severe thunderstorm warning for this county, until six o'clock. Go inside, and stay away from windows.")]],
 [say("The same ham, without the repeater"),HAMS],
 [say("A rescue team"),[say("Team two, we're at the trail sign."),say("Copy. Bring the stretcher and two blankets."),say("I can hear somebody calling, north of the creek."),
  say("Found them. Cold, but fine."),say("We need one more rope up here.")]],
 [say("They heard you"),[say("We hear you. Stay where you are, and keep the light on."),say("Help is on its way. Is anybody hurt?"),say("Good that you called. How many of you are there?")]],
 [say("A fire department, in P25"),[say("Engine four, we're at the school. It was only burned toast."),say("Engine two can go home. Thanks, everybody."),say("Ladder one. The cat is down from the tree.")]],
 // Encrypted (SECRET): nobody knows.
 null,
 [say("Somebody on duty"),[say("I'm back in the car. What's next?"),say("The road is clear again."),say("Copy that. Two minutes.")]]];
// The next one of those kinds says nothing that anybody else could hear.
const SECRET=VOICES.indexOf(null,1);

const sleep=ms=>new Promise(ok=>setTimeout(ok,ms));
const toText=b=>{let s='';for(let i=0;i<b.length;i+=8192)s+=String.fromCharCode(...b.subarray(i,i+8192));return btoa(s)};
const toBytes=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
const shelf=name=>({get:k=>{try{return localStorage.getItem(name+k)}catch{return null}},set:(k,v)=>{try{v===null?localStorage.removeItem(name+k):localStorage.setItem(name+k,v)}catch{}}});

// A button that's held down, with a finger, the mouse or the keyboard.
const press=(b,on,off)=>{
 let down=false,soon=0,tap=0,typed=0;
 const begin=()=>{clearTimeout(soon);soon=0;if(!down){down=true;on()}},end=()=>{clearTimeout(soon);clearTimeout(tap);soon=tap=0;if(down){down=false;off()}};
 // As short as a finger can, but long enough for the eye.
 const short=()=>{begin();clearTimeout(tap);tap=setTimeout(end,90)};
 b.addEventListener('pointerdown',e=>{e.preventDefault();(b.closest('.radio')??b).focus({preventScroll:true});try{b.setPointerCapture(e.pointerId)}catch{}
  // A finger may only want to move the page. Then the browser takes it over within a moment, and nothing was pressed.
  if(e.pointerType==='touch')soon=setTimeout(begin,80);else begin()});
 b.addEventListener('pointerup',()=>{if(soon)short();else if(!tap)end()});
 for(const e of['pointercancel','lostpointercapture'])b.addEventListener(e,()=>{if(!tap)end()});
 b.addEventListener('contextmenu',e=>e.preventDefault());
 // A screen reader only clicks. Fingers and the mouse have pressed already.
 b.addEventListener('click',e=>{if(!e.detail&&performance.now()-typed>300)short()});
 b.addEventListener('keydown',e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();e.stopPropagation();if(!e.repeat)begin()}});
 b.addEventListener('keyup',e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();e.stopPropagation();typed=performance.now();end()}});
};

// The examples: which key, how long, and how long to look at the result. Instead of a key there may be something to do and to undo again.
const HOLD=1150,HOME=[['exit',HOLD,250],['band'],['1']],OPENED=[['exit',HOLD,250]],again=(n,step)=>Array(n).fill(step);
// The apps, in the order of the radio's own list (firmware/core/src/ui/icons.txt). The orange key opens it, and then it's down to one of them, and in.
const APPS='steps phrases lingo spell learn exam position band calls edit texts sideband finder hide quiet share'.split(' '),app=(name,ms=900)=>[['vfo',90,500],...again(APPS.indexOf(name),['down',90,220]),['menu',90,ms]];
// Whoever hasn't said yet that they're a ham does it now: the talk button asks.
const ham=x=>x.info()[10]&4?[]:[['ptt',90,1800],['menu',90,900],['down'],['menu',90,900],['exit',90,900]];
const EXAMPLES={
 scan:[say("Scan for voices"),()=>[...HOME,['up',HOLD]]],
 everyone:[say("Everyone at once"),()=>[...HOME,['side']]],
 match:[say("Match a friend's radio"),x=>[...HOME,['menu'],['up'],['menu',90,1300],[x.friend,0,3400],['menu']]],
 nearest:[say("The nearest repeater"),()=>[...OPENED,['band'],['2'],['4']]],
 direct:[say("Hear them directly"),x=>[...OPENED,['band'],['2'],['4',90,1500],[()=>x.core.somebody_talks(),0,1300],['menu',90,300],...again(4,['down',90,120]),['menu',90,3000],['exit']]],
 tones:[say("Dial with touch tones"),x=>[...OPENED,['band'],['2'],['4',90,1500],...ham(x),
  [on=>on&&x.button(true),0,600],...'146#'.split('').map(k=>[k==='#'?'hash':k,220,330]),[on=>on&&x.button(false),0,100]]],
 // S, A, M: the radio only asks once who one is.
 message:[say("Send a message"),x=>[...OPENED,['band'],['2'],['1',90,1500],...ham(x),
  ...app('texts'),...x.info()[10]&8?[]:[...again(4,['7',90,160]),['2',90,330],['6',90,1300],['menu',90,1300]],
  ['menu',90,900],...again(4,['down',90,500]),['menu',90,600]]],
 morse:[say("Read Morse"),()=>[...OPENED,['band'],['2'],['1',90,1100],...app('sideband',1100),['menu']]],
 weather:[say("The weather"),()=>[...OPENED,['star']]],
 // The first of fifteen: it says what to do, goes there, and has noticed after two seconds that somebody was heard.
 steps:[say("First steps"),()=>[...OPENED,['band'],['2'],['1',90,1100],...app('steps',1200),['menu',90,1900],['menu',90,3000]]],
 // The words for the first call, and they stay there while one says them. S, A, M, if it doesn't know yet who one is. Before them it says that others will hear it, and where.
 words:[say("What do I say?"),x=>[...OPENED,['band'],['2'],['1',90,1500],...ham(x),
  ...x.info()[10]&8?app('phrases',3200):[...app('phrases'),...again(4,['7',90,160]),['2',90,330],['6',90,1300],['menu',90,3200]],
  ['menu'],['menu',90,2600],['ptt',3600,1500]]],
 // 7 goes to P, and once more to Q. From there it's seven lines down.
 lingo:[say("What does QSL mean?"),()=>[...OPENED,['band'],['2'],['1',90,1100],...app('lingo',1100),['7',90,500],['7',90,700],...again(7,['down',90,170]),['menu',90,3000]]],
 // K, A, T, E on the number keys.
 spelling:[say("Spell a name"),()=>[...OPENED,['band'],['2'],['1',90,1100],...app('spell'),
  ['5'],['5',90,1300],['2',90,1300],['8',90,1300],['3'],['3',90,2000]]],
 frequency:[say("Type a frequency"),x=>[...HOME,['vfo',HOLD],...String(Math.floor(x.info()[9]/1000)).split('').map(d=>[d,90,260])]],
 // Who has switched talking on already sees it asked all the same.
 talk:[say("Talk for the first time"),x=>[...HOME,['5'],...x.info()[10]&1?[['menu'],['down'],['down'],['menu',90,900],['exit',90,900]]:[],['ptt',900,1600],['menu',90,2600],['menu'],['ptt',2600]]],
 heard:[say("What's on the air?"),()=>[...HOME,['band'],['0']]],
 // From 860.5 MHz on: the scan goes past an encrypted call and stops at one that everybody may hear. Then the encrypted one alone.
 digital:[say("Hear a digital voice"),()=>[...HOME,['vfo',HOLD],...'860500'.split('').map(d=>[d,90,260]),[()=>{},0,900],['up',HOLD]]],
 secret:[say("An encrypted call"),()=>[...HOME,['vfo',HOLD],...'860550'.split('').map(d=>[d,90,260])]],
 band:[say("See the band"),()=>[...OPENED,['band'],['2'],['1',90,1100],...app('band',600)]],
 // The scan stops at somebody or other, and then they're on the list.
 calls:[say("Who was on the air?"),()=>[...HOME,['up',HOLD,9000],['exit',HOLD,400],...app('calls',2500)]],
 // Channel 5, kept, and what one can do with it.
 channels:[say("Your own channels"),()=>[...HOME,['5',90,1100],['ab',HOLD,900],['exit'],...app('edit',1500),['menu',90,2500]]],
 quiet:[say("A quiet channel"),()=>[...HOME,['5',90,1100],...app('quiet',9000)]],
 // W7XYZ, which nobody can have: an X is never the first letter after the digit. Whatever stood there before is wiped first.
 hide:[say("Hide a radio"),x=>[...OPENED,['band'],['2'],['1',90,1500],...ham(x),['menu',HOLD],...again(3,['up',90,250]),['menu',90,700],...again(8,['band',90,60]),['9',90,1200],...again(5,['7',90,110]),[()=>{},0,1100],
  ...again(2,['9',90,110]),[()=>{},0,1100],...again(3,['9',90,110]),[()=>{},0,1100],...again(4,['9',90,110]),[()=>{},0,1100],['menu',90,700],['exit',HOLD,400],...app('hide',1500),['menu',90,6000],['exit']]],
 // The seventh line of the groups, over the end of the first page, and then through all of its channels.
 hunt:[say("Find a transmitter"),x=>[...OPENED,['band'],['2'],['1',90,1100],...app('finder',1100),[()=>x.core.hide(),0,100]]],
 learn:[say("Learn Morse"),()=>[...OPENED,['band'],['2'],['1',90,1100],...app('learn',1100)]],
 exam:[say("Practice for the license"),()=>[...OPENED,['band'],['2'],['1',90,1100],...app('exam',1500),['menu',90,3500],['1',90,3000]]],
 share:[say("Share a channel"),()=>[...HOME,['5',90,1100],...app('share',1100)]],
 train:[say("Wait for a train"),()=>[...HOME,['band',90,900],...again(6,['down',90,330]),['menu',90,900],['up',HOLD]]],
 // Three and nine, two families, go on the small list with the blue key held. One press shows it, another one scans it. Red closes what comes after holding it, whichever that is: whoever does this twice has them on it already.
 two:[say("Scan your favorites"),()=>[...HOME,['3',90,1200],['ab',HOLD,900],['exit'],['9',90,1200],['ab',HOLD,900],['exit'],['ab',90,1900],['ab']]],
 hands:[say("Talk with your hands full"),x=>[...HOME,['5'],...x.info()[10]&1?[]:[['ptt',90,1600],['menu',90,2600],['menu',90,900]],['4',HOLD],['menu'],['menu',90,900],['exit',90,1200],
  [x.speak,0,3200]]],
 // A family talks on 3 now and then.
 music:[say("Music, until a call comes"),()=>[...HOME,['3',90,3300],['band'],['5'],['up'],['up']]],
 // Five, where nobody talks: the radio only looks in on the weather when it's quiet.
 storm:[say("A storm warning"),x=>[...HOME,['5'],...x.info()[10]&2?[]:[['menu',HOLD],...again(5,['up']),['menu',90,900],['exit']],[()=>x.core.storm(),0,100]]],
 // In Chicago the sixth one of the list is the police, with 152 channels. Somebody is on one of them now and then.
 police:[say("Police and fire around you"),()=>[...OPENED,['band'],['8',90,900],...again(5,['up',90,420]),[()=>{},0,2600]]],
 // The second time the radio doesn't ask any more: every channel is open until it's turned off.
 help:[say("Call for help"),x=>[...OPENED,['band'],['8'],...again(4,['torch',90,180]),...x.info()[0]&64?[['torch',90,7000]]:[['torch',90,2600],['menu',90,7000]],['up',90,1700],
  [on=>on&&x.button(true),0,2600],[on=>on&&x.button(false),0,300],[()=>x.core.somebody_talks(),0,100]]],
 // First it has to know what home is like.
 drive:[say("A long drive"),x=>[['exit',HOLD,3200],[x.drives,0,300]]],
 language:[say("Another language"),()=>[...OPENED,['menu',HOLD],...again(4,['up']),['menu'],['down'],['down'],['menu'],['exit']]]};

// Puts the radio to work in `box`, which holds radio.html. `core` gives the program, `lists`, `safety`, `words` and `exams` are the files for its memory chip. The page hears of what's on the
// air by `says(who, what, kind)` (in, out, secret, alarm, trip, off, dark or quiet), of a finger at the keys by `touched()`, of every key that goes down or up, also in the examples, by `fingers(key, down)`, and by `friends` and
// `voices` whether the friend's radio or the owner's voice is on. `listens()` says whether the computer's own keys are for the radio right now. What the radio remembers lies in the
// browser's storage under names that begin with `keeps`. `tongue` is the number of the language that the radio goes back to after the example with another one.
async function mountRadio(box,{core,lists,safety,words,exams,keeps='beowulf.',tongue=0,says=()=>{},touched=()=>{},fingers=()=>{},friends=()=>{},voices=()=>{},listens=()=>true}){
 const kept=shelf(keeps),$=q=>box.querySelector(q),cv=$('canvas'),dots=document.createElement('canvas'),still=matchMedia('(prefers-reduced-motion: reduce)');
 let r,saved=0,said='',plays=0,trip='',speaks=false,used=false,lent=null,shown='';
 const chip=(at,n)=>new Uint8Array(r.memory.buffer,r.chip_at()+at,n);
 const put=(at,b)=>{r.chip_at();chip(at,b.length).set(b)};
 const info=()=>new Int32Array(r.memory.buffer,r.info(),16);
 // What the radio remembers: the settings, the owner's channels, the messages with the call sign behind them, and what one has learned: Morse, and the questions of each exam.
 const parts=()=>[['settings',r.settings_at(),16384],['mine',0,32000],['texts',0x1A0000,20480],['learned',0x1A5000,20480]];
 // It's saved once its owner has pressed something here. But when another tab has saved since, that's the newer one, and an old tab that's closed last undoes nothing.
 const save=()=>{if(lent||!used)return;
  for(const[k,at,n]of parts()){const b=chip(at,n);let l=0;b.forEach((v,i)=>{if(v!==255)l=i+1});kept.set(k,l?toText(b.subarray(0,l)):null)}};

 const tone=t=>t?t<10000?say("tone {hertz} Hz",{hertz:(t/10).toFixed(1)}):say("digital code {code}",{code:String(t%10000).padStart(3,'0')}):say("no code");
 const tell=(who,what,kind)=>{const s=who+what;if(s!==said){said=s;says(who,what,kind)}};
 const look=()=>{
  const i=info(),l=i[0];
  $('.led').className='led'+(l&2?' red':l&1?' green':'');
  $('.lamp').classList.toggle('on',!!(l&8)||still.matches&&!!(l&32));
  cv.classList.toggle('dim',!(l&4)&&!!(l&16));
  if(!(l&16))tell(say("Off"),say("The knob on top turns it on again."),'off');
  else if(i[5]){
   const mhz=(i[5]/1e6).toFixed(4).replace(/0$/,''),code=tone(i[7]);
   const on=i[6]===2?say("{mhz} MHz, high power, {code}. Nothing is really sent.",{mhz,code}):i[6]===1?say("{mhz} MHz, medium power, {code}. Nothing is really sent.",{mhz,code})
    :say("{mhz} MHz, low power, {code}. Nothing is really sent.",{mhz,code});
   tell(speaks?say("You're on the air, hands-free"):say("You're on the air"),
    i[11]?say("Touch tone {key}.",{key:String.fromCharCode(i[11])})+' '+on:speaks?say("“Both my hands are full, and I can still talk.”")+' '+on:on,'out')}
  else if(i[1]===SECRET)tell(say("An encrypted call"),say("Only their own radios can play it. This one stays quiet and shows a padlock, and a scan goes on."),'secret');
  else if(i[1]){const[who,all]=VOICES[i[1]];tell(who,say("“{words}”",{words:all[Math.abs(i[2])%all.length]}),'in')}
  else if(i[12])tell(say("Your friend writes back"),say("Their radio has confirmed your message by itself. Both need “Messages” open, on the same channel."),'in');
  else if(i[13]&2)tell(say("Somebody has hidden a transmitter"),say("You hold the radio to your chest and turn around once. Where the signal is weakest, it's behind you."),'in');
  else if(i[13]&4)tell(say("That way!"),say("The closer you get, the higher the number, and the faster the radio beeps."),'in');
  else if(i[13])tell(say("A beacon, far away"),say("It sends Morse, day and night, so that others know how far the waves carry. The radio reads it for you."),'in');
  else if(l&32)tell(say("The alarm"),say("Light and loudspeaker say SOS: three short, three long, three short. Any key ends it."),'alarm');
  else if(trip)tell(say("A long drive later"),say("You turn the radio on again in {city}. It takes some seconds to find out.",{city:trip}),'trip');
  else if(!(l&4))tell(say("The light is out"),say("That saves the battery. Any key brings it back."),'dark');
  else tell(say("The speaker is quiet"),say("Nobody is talking on this channel right now."),'quiet');
  if(i[14]!==saved){saved=i[14];save()}
 };
 // Every dot is enlarged to a whole number of pixels here, a few more than there's room for, and the browser shrinks that smoothly. Left to itself it can
 // aim right between two rows of dots, and then there are specks.
 dots.width=160;dots.height=128;
 const dx=dots.getContext('2d'),picture=dx.createImageData(160,128),glasses=[];
 const enlarge=c=>{const x=c.getContext('2d');x.imageSmoothingEnabled=false;x.drawImage(dots,0,0,c.width,c.height)};
 const fit=c=>{const k=Math.max(1,Math.ceil(c.clientWidth*devicePixelRatio/160));if(c.width!==160*k){c.width=160*k;c.height=128*k;enlarge(c)}};
 const eyes=new ResizeObserver(all=>all.forEach(e=>fit(e.target)));
 // The same screen may be shown in more than one place.
 const showOn=c=>{glasses.push(c);eyes.observe(c)};
 showOn(cv);
 const paint=()=>{picture.data.set(new Uint8ClampedArray(r.memory.buffer,r.screen(),81920));dx.putImageData(picture,0,0);glasses.forEach(enlarge)};
 let was=0,rest=0;
 // Morse, for whoever learns it, and the radio's own beeps: the only sounds this page makes. The tone goes on and off a twentieth of a second later than in the radio, but as evenly.
 let audio=null,loud=null,horn=null,bell=null;
 // An iPhone only lets a page make a sound that began with a finger: so whoever plays the lesson calls this at once.
 const wake=()=>{if(typeof AudioContext==='undefined')return;
  if(!audio){audio=new AudioContext();loud=audio.createGain();loud.gain.value=0;const o=audio.createOscillator();o.frequency.value=700;o.connect(loud).connect(audio.destination);o.start()}
  if(audio.state==='suspended')audio.resume().catch(()=>{})};
 const hush=()=>{for(const g of[loud,bell])if(g){g.gain.cancelScheduledValues(0);g.gain.setTargetAtTime(0,audio.currentTime,.003)}};
 document.addEventListener('visibilitychange',()=>{if(document.hidden)hush()});
 const sound=()=>{const t=new Uint32Array(r.memory.buffer,r.tones(),64);if(!t[0]||typeof AudioContext==='undefined')return;
  if(!audio)wake();
  if(audio.state==='suspended')audio.resume().catch(()=>{});
  for(let i=1;i<=t[0];i++)loud.gain.setTargetAtTime(t[i]&1?.12:0,Math.max(audio.currentTime,audio.currentTime+.05-(t[i]>>>1)/1000),.003)};
 // A beep: every four milliseconds its tone, and where that changes the wave goes on.
 const ring=()=>{const t=new Uint32Array(r.memory.buffer,r.beep(),128);if(!t[1]||typeof AudioContext==='undefined')return;wake();
  if(!bell){horn=audio.createOscillator();bell=audio.createGain();bell.gain.value=0;horn.connect(bell).connect(audio.destination);horn.start()}
  let at=audio.currentTime+.03+t[0]/1000,was=0;
  for(let i=0;i<=t[1];i++,at+=.004){const hz=i<t[1]?t[2+i]:0;if(hz===was)continue;if(hz)horn.frequency.setValueAtTime(hz,at);if(!hz||!was)bell.gain.setTargetAtTime(hz?.1:0,at,.0015);was=hz}};
 const frame=now=>{requestAnimationFrame(frame);const ms=Math.min(250,now-was)+rest;was=now;rest=ms%1;if(r.run(ms|0))paint();sound();ring();look()};

 // Fingers.
 const show=(k,on)=>{$(`[data-k="${k}"]`)?.classList.toggle('hit',on);fingers(k,on)};
 let held='';
 const down=k=>{if(k==='ptt')r.talk(1);else{if(held)up(held);held=k;r.key(CODE[k]??+k)}show(k,true)};
 const up=k=>{if(k==='ptt')r.talk(0);else if(held===k){held='';r.key(255)}show(k,false)};
 let thumb=false;
 const button=on=>{thumb=on;(on?down:up)('ptt')};
 // The friend's radio is set to one of these, and speak() is the owner's own voice.
 const FRIENDS=[[5,12],[14,7],[8,38],[20,22],[3,61]],mate=FRIENDS[Math.random()*FRIENDS.length|0];
 const friend=on=>{r.friend(on?mate[0]:0,mate[1]);friends(on)},speak=on=>{speaks=on;r.speak(on);voices(on)};
 const stop=()=>{plays++;if(thumb)button(false);friend(false);speak(false);hush()};
 // Turned off in Chicago, turned on in Milwaukee, or the other way round. Ten seconds later the radio asks.
 const drives=on=>{if(!on)return;const to=info()[8]===53202?60601:53202,me=plays;r.turn_off();
  setTimeout(()=>{if(me!==plays)return x.on()||turnOn();r.drive(to);turnOn();trip=to===53202?'Milwaukee':'Chicago';setTimeout(()=>trip='',9000)},1600)};
 const on=()=>!!(info()[0]&16),turnOn=()=>{hush();r.turn_on();saved=0};
 // Time passes for the radio, but not for whoever looks at it.
 const skip=ms=>{for(;ms>0;ms-=100)r.run(Math.min(ms,100));paint()};
 // An example only borrows the radio. Before the next one it's turned off and on, with everything as its owner had it: no alarm that runs on, no channel that's open, no other language or town.
 const lend=()=>{r.turn_off();if(lent)parts().forEach(([,at],i)=>put(at,lent[i]));else{save();lent=parts().map(([,at,n])=>chip(at,n).slice())}
  trip='';turnOn();if(info()[8])r.drive(info()[8]);skip(2100)};
 // A finger at the radio: from here on it's their own, with what the example has left on it, but in their own language.
 const mine=()=>{touched();stop();if(lent){lent=null;if(shown==='language')r.language(tongue)}shown='';used=true;if(audio)wake()};

 const x={info,button,drives,down,up,stop,showOn,paint,on,friend,speak,skip,wake,
  // Whoever sets it up by the page's own buttons gets their own radio back first, and what they do is saved.
  own(){stop();if(lent){lend();lent=null}shown='';used=true},
  // An example that's running ends where it is, and what it holds down stays down.
  interrupt(){plays++},
  // Steps like those of the examples, until something else begins. True if they got to the end.
  async steps(all){const me=plays;for(const[k,ms=90,wait=620]of all){while(document.hidden&&me===plays)await sleep(200);if(me!==plays)return false;
   if(typeof k==='function'){k(true);await sleep(wait);if(me===plays)k(false);await sleep(500)}else{down(k);await sleep(ms);up(k);await sleep(wait)}}return me===plays},
  // An example by its name. The questions of the first start are answered for whoever hasn't.
  async play(name,zip=60601){stop();lend();shown=name;if(r.answer_questions(zip))skip(2100);return x.steps(EXAMPLES[name][1](x))},
  knob(){mine();if(on())r.turn_off();else turnOn()},
  // Police, fire and towns, for a page that fetches them when the radio is on already.
  nearby(b){put(r.safety_at(),b);r.lists_came()},
  // As it comes from the shop.
  fresh(){stop();lent=null;shown='';for(const[k,at,n]of parts()){chip(at,n).fill(255);kept.set(k,null)}turnOn()}};

 r=x.core=await core();
 put(r.lists_at(),lists);if(safety)put(r.safety_at(),safety);if(words)put(r.languages_at(),words);if(exams)put(r.exams_at(),exams);
 for(const[k,at]of parts()){const s=kept.get(k);if(s)try{put(at,toBytes(s))}catch{}}
 // The radio as a whole can be where the keyboard is: a key that was pressed with the mouse doesn't keep Enter and the space bar for itself.
 const body=box.matches('.radio')?box:$('.radio');body.tabIndex=-1;body.style.outline='none';
 box.querySelectorAll('[data-k]').forEach(b=>press(b,()=>{mine();down(b.dataset.k)},()=>up(b.dataset.k)));
 $('.knob').addEventListener('click',()=>x.knob());
 // The computer's own keys, except where they mean something else.
 // Which one it was when it went down: whoever lets go of Shift first lets go of an 8, and not of a star.
 const typed={};
 addEventListener('keydown',e=>{if(!listens()||e.ctrlKey||e.metaKey||e.altKey||e.target.closest('a,input,textarea,select,summary,[data-own-keys]'))return;const k=keyOf(e);
  if(!k||e.target.closest('button')&&(e.key==='Enter'||e.key===' '))return;e.preventDefault();if(!e.repeat){typed[e.code]=k;mine();down(k)}});
 addEventListener('keyup',e=>{const k=typed[e.code];delete typed[e.code];if(k)up(k)});
 addEventListener('blur',()=>{if(held)up(held);up('ptt')});
 // The radio saves what's new when it has been quiet for a while, or when it's turned off. Whoever leaves the page turns it off, and whoever comes back finds it on.
 let left=false;
 addEventListener('storage',e=>{if(parts().some(([k])=>e.key===keeps+k))used=false});
 addEventListener('pagehide',()=>{stop();if(on()){left=true;r.turn_off()}save()});
 addEventListener('pageshow',()=>{if(left){left=false;turnOn()}});
 r.turn_on();was=performance.now();requestAnimationFrame(frame);
 box.radio=x; // for the tests, and for whoever is curious
 return x;
}
