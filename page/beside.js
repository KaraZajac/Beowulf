// Beowulf beside other radios: price, built-in repeaters, and what each one can do. page.html shows it, and so does the website (site/).
// Where every box comes from is in docs/COMPARISON.md. The first radio is Beowulf; its two numbers come from the lists, build.sh puts them in.
// A plain script without imports, which expects say(text, values) like player.js.
const REPEATERS=/*REPEATERS*/0,AIRPORTS=/*AIRPORTS*/0;

// Name, on what, dollars, repeaters, more about it, its short name.
const RADIOS=[
 ["Beowulf",say("on a Baofeng UV-5RM"),39,REPEATERS,say("FM repeaters of the whole US, the nearest to your ZIP code first. The radio costs $39 at Amazon, the firmware nothing.")],
 [say("Factory firmware"),say("on the same radio"),39,0,say("Every repeater is typed in by hand or comes from a computer."),say("Factory")],
 ["Quansheng UV-K5",say("with F4HWN's firmware"),40,0,say("Every repeater is typed in by hand or comes from a computer. $40 at Radioddity."),"UV-K5"],
 ["BTECH UV-PRO","",198,0,say("Channels come from a phone, or by hand. $197.89 at BTECH."),"UV-PRO"],
 ["Yaesu FT5DR","",475,0,say("Its manuals don't mention a list. $474.95 at GigaParts, less with a rebate."),"FT5DR"],
 ["Kenwood TH-D75A","",650,1500,say("Digital repeaters (D-STAR) only, and you pick them by state. $649.95 at GigaParts, less with a rebate."),"TH-D75A"],
 ["Icom ID-52A PLUS","",750,2500,say("That's how many fit. Digital and FM, the nearest 20 by GPS. Icom doesn't say how many come with it. $749.95 at DX Engineering."),"ID-52A PLUS"]];

const yes=(more=say("yes"))=>['yes',more],some=(more=say("partly"))=>['some',more],no=(more=say("no"))=>['no',more];
const FEATURES=[
 [say("Knows what's around you")],
 [say("Repeaters built in"),yes(say("{n}, the whole US",{n:REPEATERS})),no(),no(),no(),no(),some(say("up to {n}, digital ones",{n:1500})),yes(say("up to {n}",{n:2500}))],
 [say("The nearest ones first"),yes(say("by ZIP code")),no(),no(),no(),no(),no(say("you pick the state")),yes(say("by GPS"))],
 [say("Airports built in"),yes(say("{n}",{n:AIRPORTS})),no(),no(),no(),no(),no(),no()],
 [say("Weather radio"),yes(say("the nearest one, by name")),yes(),some(say("some versions")),yes(),yes(),yes(),yes()],
 [say("Family radio built in"),yes(say("channels and codes")),no(),no(),no(),no(),no(),no()],
 [say("Finds a friend's channel"),yes(say("channel and code")),some(say("frequency and tone")),some(say("frequency and tone")),some(say("frequency and tone")),some(say("only the tone")),
  some(say("only the tone")),some(say("only the tone"))],
 [say("Shows who's talking"),yes(say("all channels as bars")),no(),some(say("some versions")),no(),yes(say("{n} channels",{n:79})),some(say("with a computer")),yes(say("the band as a picture"))],
 [say("Set up without a computer"),yes(say("ZIP code, a few questions")),no(say("channel by channel")),no(say("channel by channel")),some(say("with a phone")),no(say("channel by channel")),
  some(say("digital repeaters only")),some(say("repeaters only"))],
 [say("For beginners")],
 [say("Practice for the ham license"),yes(say("all three exams")),no(),no(),no(),no(),no(),no()],
 [say("Lessons in Morse code"),yes(),no(),no(),no(),no(),no(),no()],
 [say("Explains what hams say"),yes(say("{n} words",{n:80})),no(),no(),no(),no(),no(),no()],
 [say("Every day")],
 [say("Battery saver"),yes(),yes(),yes(),yes(),yes(),yes(),yes()],
 [say("Hands-free talking (VOX)"),yes(),yes(),yes(say("most versions")),yes(),yes(),some(say("with a headset")),some(say("with a headset"))],
 [say("Tunes 800 and 900 MHz"),yes(say("to listen")),no(),yes(say("to listen")),no(),yes(say("to listen")),no(),no()],
 [say("Listens to two channels"),yes(say("in turn, or up to {n}",{n:8})),yes(say("in turn")),yes(say("in turn")),yes(say("in turn")),yes(say("at the same time")),yes(say("at the same time")),yes(say("at the same time"))],
 [say("FM radio"),yes(say("your stations, by name")),yes(),some(say("some versions")),yes(),yes(),yes(),yes()],
 [say("Storm alert"),yes(),no(),no(),yes(),yes(),yes(),yes()],
 [say("Touch tones, for repeaters"),yes(),yes(),yes(),yes(),yes(),yes(),yes()],
 [say("Hears others without the repeater"),yes(),no(),yes(),no(),yes(),yes(),yes()],
 [say("Messages from radio to radio"),yes(),no(),no(),yes("APRS"),yes("APRS"),yes("APRS"),yes("D-STAR")],
 [say("Listens to SSB and Morse"),yes(say("Morse as text")),no(),some(say("only SSB")),no(),no(),yes(),no()],
 [say("Hears digital voices"),some("P25"),no(),no(),no(),yes("C4FM"),yes("D-STAR"),yes("D-STAR")],
 [say("Reads the screen aloud"),no(),yes(),no(),no(),no(),yes(),yes()],
 [say("Turns itself off if forgotten"),no(),no(),yes(),yes(),yes(),yes(),yes()],
 [say("Free and open source"),yes(),no(),yes(),no(),no(),no(),no()],
 [say("Needs other hardware")],
 [say("GPS, sends your position"),no(),no(),no(),yes(),yes(),yes(),yes()],
 [say("Talks in a digital voice"),no(),no(),no(),no(),yes("C4FM"),yes("D-STAR"),yes("D-STAR")],
 [say("Bluetooth"),no(),no(),no(),yes(),yes(),yes(),yes()],
 [say("Records what was said"),no(),no(),no(),no(),yes(),yes(),yes()],
 [say("Survives water"),no(),no(),no(),yes(say("a dip")),yes(say("a dip")),some(say("splashes")),yes(say("a dip"))]];

const dollars=n=>'$'+n;
// The table, as HTML. Column by column the same radios as in RADIOS.
const besideTable=()=>{
 const col=i=>i?`o o${i}`:'me',cell=([k,more],i)=>`<td class="${col(i)}"><div class="${k}"><i></i><span>${more}</span></div></td>`;
 const head=([n,on,cost],i)=>`<th scope="col" class="${col(i)}"><b>${i?n.replace(' ','<br>'):n}</b><small>${on.replace(/\S+$/,'<span>$&</span>')}</small><small>${dollars(cost)}</small></th>`;
 const row=([f,...c])=>c.length?`<tr><th scope="row">${f}</th>${c.map(cell).join('')}</tr>`:`<tr class="part"><th>${f}</th>${RADIOS.map((_,i)=>`<td class="${col(i)}"></td>`).join('')}</tr>`;
 return `<thead><tr><th><span class="unseen">${say("What it can do")}</span></th>${RADIOS.map(head).join('')}</tr></thead><tbody>${FEATURES.map(row).join('')}</tbody>`};

// The bars: price and repeaters, each row with what more there is to say about it, and the box that shows it.
const besideBars=()=>{
 const most=[2,3].map(k=>Math.max(...RADIOS.map(r=>r[k])));
 const many=(n,i)=>!n?say("none"):i?say("up to {n}",{n}):say("{n}",{n});
 const title=(radio,n,i)=>!n?say("{radio}: no repeaters",{radio}):i?say("{radio}: up to {n} repeaters",{radio,n}):say("{radio}: {n} repeaters",{radio,n});
 const bar=(v,text)=>`<span class="bar"><i style="--v:${v}"></i>${text}</span>`;
 return RADIOS.map(([n,on,cost,reps,more],i)=>`<div tabindex="0"${i?'':' class="me"'} aria-describedby="tip"><span><b>${n}</b>${on?`<small>${on}</small>`:''}</span>${
  bar(cost/most[0],dollars(cost))}${bar(reps/most[1],many(reps,i))}<span class="about" hidden><b>${title(n,reps,i)}</b> <span>${more}</span></span></div>`).join('')
  +'<div class="tip" id="tip" role="tooltip" hidden></div>'};

// Which radio stands beside Beowulf where there isn't room for all.
const besidePick=()=>RADIOS.slice(1).map((r,i)=>`<label><input type="radio" name="beside" id="beside${i+1}" value="${i+1}"><span>${r[5]}</span></label>`).join('');

// Brings them to life: the bars show more about a row, and `pick` chooses for the table.
function besideTips(bars){
 const tip=bars.querySelector('.tip');
 bars.querySelectorAll('[tabindex]').forEach(row=>{
  const show=()=>{tip.replaceChildren(...row.querySelector('.about').cloneNode(true).childNodes);tip.hidden=false;
   const below=row.offsetTop+row.offsetHeight+4;tip.style.top=(below+tip.offsetHeight>bars.offsetHeight+60?row.offsetTop-tip.offsetHeight-4:below)+'px'};
  const hide=()=>{if(document.activeElement!==row)tip.hidden=true};
  row.addEventListener('pointerenter',show);row.addEventListener('pointerleave',hide);row.addEventListener('focus',show);row.addEventListener('blur',()=>tip.hidden=true);
  row.addEventListener('keydown',e=>{if(e.key==='Escape')tip.hidden=true})});
}
function besideChoice(table,pick){
 const choose=n=>{pick.querySelector(`[value="${n}"]`).checked=true;table.querySelectorAll('.o').forEach(c=>c.classList.toggle('on',c.classList.contains('o'+n)))};
 pick.addEventListener('change',e=>choose(e.target.value));choose(innerWidth<700?1:4);
}
