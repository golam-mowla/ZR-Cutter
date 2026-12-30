/* ZR Cutter add-on: seek step, J/L, [ ], markers, H M S F boxes, subtitle editor */
(()=>{
let step={n:5,u:"s"},show={h:1,m:1,s:1,f:1},marks=[],cues=[],timer=0,fwd=0,owner="",last={};
const el=(h)=>{const d=document.createElement("div");d.innerHTML=h;return d.firstElementChild};
const seek=t=>{vid.currentTime=Math.max(0,Math.min(D,t));tick()};
const jump=d=>{vid.pause();const size={f:1/FPS,s:1,m:60}[step.u]*step.n;seek(vid.currentTime+d*size)};
const stop=()=>{clearInterval(timer);timer=0;fwd=0;vid.playbackRate=parseFloat($("#rate").value)};
const nf=()=>Math.round(FPS);
const split=t=>{const n=Math.round(t*nf());return{h:n/(3600*nf())|0,m:(n/(60*nf())|0)%60,s:(n/nf()|0)%60,f:n%nf()}};
const join=p=>p.h*3600+p.m*60+p.s+p.f/nf();

const bar=el(`<div class="pbar" id="xbar"><button class="b s" data-x="back">◀ Step</button><button class="b s" data-x="next">Step ▶</button>
<input id="xn" type="number" min="1" value="5" aria-label="Step size" style="width:70px"><select id="xu" aria-label="Step unit"><option value="f">frame</option><option value="s" selected>second</option><option value="m">minute</option></select>
<button class="b s" data-x="mark">Add marker</button><span class="l">← → step (Shift ×10) · J L shuttle · [ ] go to In / Out</span><div id="xmarks" style="display:flex;gap:6px;flex-wrap:wrap;width:100%"></div></div>`);
$("#pl").append(bar);
const over=el(`<div id="xsub" style="position:relative;height:0;top:-4em;text-align:center;pointer-events:none;color:#fff;text-shadow:0 0 4px #000,0 0 4px #000;font-size:20px;white-space:pre-line"></div>`);
vid.after(over);
const drawMarks=()=>$("#xmarks").innerHTML=marks.map((t,i)=>`<button class="b s" data-mk="${i}">${ft(t)}</button><button class="b s" data-md="${i}" aria-label="Delete marker">✕</button>`).join("");
const live=()=>{const t=vid.currentTime,c=tool=="subs"&&cues.find(c=>t>=c.a&&t<c.b);over.textContent=c?c.text:""};
["timeupdate","seeked"].forEach(e=>vid.addEventListener(e,live));
bar.addEventListener("input",()=>{step={n:Math.max(1,parseInt($("#xn").value)||1),u:$("#xu").value}});
bar.addEventListener("click",e=>{const b=e.target.dataset;if(!SRC)return;
 if(b.x=="back")jump(-1);if(b.x=="next")jump(1);
 if(b.x=="mark"){marks.push(vid.currentTime);marks.sort((a,b)=>a-b);drawMarks()}
 if(b.mk!==undefined)seek(marks[b.mk]);if(b.md!==undefined){marks.splice(b.md,1);drawMarks()}});

/* H M S F boxes, added under the existing In / Out fields */
function boxes(){const host=$("#cutc");if(!host||$("#xt"))return;
 const names={h:"Hour",m:"Min",s:"Sec",f:"Frame"};
 const row=(k,name)=>`<div class="pbar" data-row="${k}"><b style="width:32px">${name}</b>${Object.keys(names).map(u=>`<label style="${show[u]?"":"display:none"}">${names[u]}<input type="number" min="0" data-u="${u}" style="width:72px"></label>`).join("")}<button class="b s r" data-set="${k}">Mark ${name}</button></div>`;
 const box=el(`<div id="xt" style="margin-top:12px"><div class="pbar"><span class="l">Type a time:</span>${Object.keys(names).map(u=>`<label class="ck"><input type="checkbox" data-show="${u}"${show[u]?" checked":""}> ${names[u]}</label>`).join("")}</div>${row("a","In")}${row("b","Out")}<span class="l" id="xerr" role="status"></span></div>`);
 host.append(box);last={};fill();
 box.addEventListener("change",e=>{const u=e.target.dataset.show;if(u){show[u]=e.target.checked?1:0;box.remove();boxes()}});
 box.addEventListener("click",e=>{const k=e.target.dataset.set;if(!k||!SRC)return;const p={};
  $$(`#xt [data-row=${k}] [data-u]`).forEach(i=>p[i.dataset.u]=show[i.dataset.u]?Math.max(0,parseInt(i.value)||0):0);
  const t=join(p),v=t/D*100;
  if(t>D){$("#xerr").textContent="That time is past the end of the video.";return}
  if(k=="a"?v>=B:v<=A){$("#xerr").textContent="In must be before Out. Nothing changed.";return}
  $("#xerr").textContent="";k=="a"?A=v:B=v;paint();upd();seek(t);fill()})}
/* refill a row only when its In / Out really changed, so typed values are not overwritten */
function fill(){["a","b"].forEach(k=>{const at=D*(k=="a"?A:B)/100;if(last[k]===at)return;last[k]=at;const p=split(at);$$(`#xt [data-row=${k}] [data-u]`).forEach(i=>i.value=p[i.dataset.u])})}
const basePaint=paint;paint=function(){basePaint();fill()};

/* Subtitle editor, inside the Subtitles menu */
const stamp=t=>ft(t).replace(".",",");
const srt=()=>cues.map((c,i)=>`${i+1}\n${stamp(c.a)} --> ${stamp(c.b)}\n${c.text}\n`).join("\n");
const sec=s=>s.replace(",",".").split(":").reduce((a,v)=>a*60+ +v,0);
const parse=x=>x.replace(/\r/g,"").split(/\n\n+/).map(b=>{const l=b.split("\n"),i=l.findIndex(s=>s.includes("-->"));if(i<0)return null;const[a,z]=l[i].split("-->");return{a:sec(a.trim()),b:sec(z.trim().split(" ")[0]),text:l.slice(i+1).join("\n").trim()}}).filter(c=>c&&c.b>c.a);
function editor(){if(tool!="subs"||$("#xed"))return;
 const box=el(`<div id="xed" style="margin-top:16px"><h4>Edit subtitles</h4><div class="pbar"><label class="b s">Load SRT / VTT<input type="file" id="xfile" accept=".srt,.vtt" hidden></label><button class="b s" data-s="add">Add line at playhead</button><button class="b s" data-s="save">Save SRT</button><button class="b s" data-s="out">Show SRT text</button></div><div class="pbar"><span class="l" id="xmsg" role="status"></span></div><div id="xlist"></div><textarea id="xsrt" rows="8" style="width:100%" readonly hidden></textarea></div>`);
 $("#panel").append(box);
 const list=()=>{$("#xlist").innerHTML=cues.map((c,i)=>`<div class="pbar" data-i="${i}"><input data-f="a" value="${ft(c.a)}" aria-label="Start" style="width:120px"><input data-f="b" value="${ft(c.b)}" aria-label="End" style="width:120px"><textarea data-f="text" rows="1" aria-label="Text" style="flex:1;min-width:180px"></textarea><button class="b s" data-s="go">Play here</button><button class="b s" data-s="del">Delete</button></div>`).join("")||'<span class="l">No lines yet.</span>';
  $$("#xlist textarea").forEach((t,i)=>t.value=cues[i].text);live();$("#xsrt").value=srt()};
 box.addEventListener("input",e=>{const r=e.target.closest("[data-i]");if(r&&e.target.dataset.f=="text"){cues[r.dataset.i].text=e.target.value;live();$("#xsrt").value=srt()}});
 box.addEventListener("change",async e=>{if(e.target.id=="xfile"){const f=e.target.files[0];if(f){cues=parse(await f.text());list()}return}
  const r=e.target.closest("[data-i]"),f=e.target.dataset.f;if(!r||f=="text")return;const c={...cues[r.dataset.i],[f]:sec(e.target.value)};if(c.b>c.a&&c.a>=0)cues[r.dataset.i]=c;list()});
 box.addEventListener("click",async e=>{if(e.target.dataset.s!="save")return;
  const msg=t=>$("#xmsg").textContent=t;
  if(!invoke)return msg("Saving works in the desktop app only.");
  if(!cues.length)return msg("Add at least one line first.");
  try{const p=await TA.dialog.save({defaultPath:stemName()+".srt",filters:[{name:"SubRip subtitles",extensions:["srt"]}]});if(!p)return;
   await invoke("save_subtitle",{path:p,data:srt()});
   const field=$("[data-k=sf]");if(field){field.value=p;field.dispatchEvent(new Event("input",{bubbles:true}))}
   msg("Saved, and selected as the subtitle file: "+p)}catch(err){msg("Could not save: "+err)}});
 box.addEventListener("click",e=>{const s=e.target.dataset.s,r=e.target.closest("[data-i]");
  if(s=="add"){const a=vid.currentTime;cues.push({a,b:Math.min(D,a+3),text:"New subtitle"});cues.sort((x,y)=>x.a-y.a);list()}
  if(s=="out"){$("#xsrt").hidden=!$("#xsrt").hidden}
  if(s=="go"){seek(cues[r.dataset.i].a+.001)}
  if(s=="del"){cues.splice(r.dataset.i,1);list()}});
 list()}

const enhance=()=>{boxes();editor();live()};
const baseRender=render;render=function(){baseRender();enhance()};
/* a new file clears markers and subtitle lines */
vid.addEventListener("loadedmetadata",()=>{if(owner&&owner!==SRC){marks=[];cues=[];drawMarks();live()}owner=SRC});

/* capture phase, so the video player's own arrow jump never runs */
addEventListener("keydown",e=>{const t=e.target;if(["INPUT","SELECT","TEXTAREA"].includes(t.tagName)||e.ctrlKey||e.metaKey||e.altKey||!$("#ov").hidden||!$("#up").hidden||!SRC)return;
 const k=e.key.toLowerCase();
 if(k=="arrowleft"||k=="arrowright"){stop();jump((k=="arrowleft"?-1:1)*(e.shiftKey?10:1))}
 else if(k=="j"){stop();vid.pause();timer=setInterval(()=>{seek(vid.currentTime-.2);if(vid.currentTime<=0)stop()},200)}
 else if(k=="l"){const r=Math.min(4,fwd*2||1);stop();fwd=r;vid.playbackRate=r;vid.play()}
 else if(k=="[")seek(D*A/100);else if(k=="]")seek(D*B/100);
 else{if(k==" ")stop();return}
 e.preventDefault();e.stopImmediatePropagation()},true);
vid.addEventListener("pause",()=>{if(fwd)stop()});
vid.addEventListener("play",()=>{if(timer)stop()});
enhance();
})();
