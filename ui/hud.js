const $=q=>document.querySelector(q);
const {listen}=window.__TAURI__.event;
const bars=Array.from({length:15},()=>{
  const bar=document.createElement('i');$('#bars').append(bar);return bar;
});
let phase;
$('#stop').onclick=async()=>{
  const stop=$('#stop');
  stop.disabled=true;
  try{await window.__TAURI__.core.invoke('stop_dictation')}
  finally{stop.disabled=false}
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
Promise.all([listen('interface',e=>setLocale(e.payload)),listen('status',e=>renderStatus(e.payload)),listen('meter',e=>meter(e.payload))])
  .then(()=>window.__TAURI__.core.invoke('snapshot')).then(s=>{
    setLocale(s.settings.interface==='system'?s.systemLanguage:s.settings.interface);
    renderStatus(s.status);
  }).then(()=>window.__TAURI__.core.invoke('mounted'));
