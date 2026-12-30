const $=q=>document.querySelector(q);
const {listen}=window.__TAURI__.event;
const bars=Array.from({length:15},()=>{
  const bar=document.createElement('i');$('#bars').append(bar);return bar;
});
icons(document);
let phase,epoch=0,lastBounds='';
const invoke=window.__TAURI__.core.invoke;
function measure(){
  if(!epoch)return;
  const live=phase==='starting'||phase==='recording';
  const r=$('#pill').getBoundingClientRect();
  const bounds=live&&document.body.dataset.actions!=='hidden'
    ?{x:Math.floor(r.x),y:Math.floor(r.y),width:Math.ceil(r.right)-Math.floor(r.x),height:Math.ceil(r.bottom)-Math.floor(r.y)}
    :{x:0,y:0,width:0,height:0};
  const key=JSON.stringify([epoch,bounds]);
  if(key===lastBounds)return;
  lastBounds=key;
  invoke('hud_bounds',{epoch,bounds});
}
new ResizeObserver(measure).observe($('#pill'));
function layout(data){
  if(!data||data.epoch<epoch)return;
  epoch=data.epoch;
  document.body.dataset.edge=data.edge;
  document.body.dataset.actions=data.actions;
  document.body.classList.toggle('at-cursor',Number.isFinite(data.cursor_dx));
  document.body.style.setProperty('--cursor-dx',(data.cursor_dx??0)+'px');
  document.body.classList.toggle('side',data.edge==='left'||data.edge==='right');
  measure();
}
const actions=document.querySelectorAll('#signal button');
// Preserve the editor's focus even on pointer-down, before click is dispatched.
$('#signal').onmousedown=e=>e.preventDefault();
for(const button of actions)button.onclick=async()=>{
  for(const b of actions)b.disabled=true;
  try{await invoke('stop_dictation',{action:button.dataset.action,epoch});}
  finally{for(const b of actions)b.disabled=false;}
};
function renderStatus(s) {
  phase=s.phase;
  const live=phase==='starting'||phase==='recording';
  $('#signal').hidden=!live;
  $('#message').hidden=live;
  if(!['recording','processing','finishing'].includes(phase)) {
    $('#caption').hidden=true;
    $('#words').textContent='';
    $('#seconds').textContent='00:00';
    bars.forEach(b=>b.style.height='3px');
  }
  $('#message').classList.toggle('copied',phase==='idle'&&s.message.startsWith('Текст скопирован'));
  $('#message').textContent=live?'':t(phase==='idle'?s.message:'Распознаю…');
  measure();
}
function meter([duration,level,caption]){
  if(phase!=='recording')return;
  const pad=n=>String(Math.floor(n)).padStart(2,'0');
  $('#seconds').textContent=pad(duration/60)+':'+pad(duration%60);
  const el=$('#words');
  if(el.textContent!==caption) {
    $('#caption').hidden=!caption;
    el.textContent=caption;
    el.scrollTop=el.scrollHeight;
  }
  const weights=bars.map((_,i)=>Math.exp(-.03*(i-7)**2));
  bars.forEach((v,i)=>{
    const rhythm=.52+.48*Math.sin(13*duration+i*.8)*Math.cos(duration*5+i*1.6);
    v.style.height=(3+level*(2+weights[i]*14)*rhythm)+'px';
  });
}
Promise.all([listen('hud-layout',e=>layout(e.payload)),listen('interface',e=>setLocale(e.payload)),listen('status',e=>renderStatus(e.payload)),listen('meter',e=>meter(e.payload))])
  .then(()=>window.__TAURI__.core.invoke('snapshot')).then(s=>{
    setLocale(s.settings.interface==='system'?s.systemLanguage:s.settings.interface);
    layout(s.layout);
    renderStatus(s.status);
  }).then(()=>window.__TAURI__.core.invoke('mounted'));
