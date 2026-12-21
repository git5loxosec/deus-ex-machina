'use strict';
window.Lab=(()=>{
  const sizes=[[320,580,'Compacto'],[360,800,'Móvil'],[768,1024,'Tablet'],[1366,768,'PC']];
  const supported=path=>names.includes(path)||/^modules\/[a-z0-9_-]{1,48}\.js$/.test(path);
  const names=['portrait.js','release.js','history.js','palette.js','vision.js','plan.js','runtime.js','index.html','studio.css','studio.js','live.js','extension.js','lab.js','universe.js','missions.js'];
  const pane=$('labPane'),canvas=$('labCanvas'),watch=$('watchCode'),choice=$('labSize');
  let timer,serial=0,selected=null,current=null,autoKey='',pending=false;
  const canWatch=()=>!demo&&!window.demSafe&&id==='dem-studio'&&!currentVersion&&supported(currentFile)&&revision!=='new';
  function frameFor(key,size,where,ops=[],assertions=null){
    const [w,h,name]=size,frame=el('iframe');
    frame.width=w;frame.height=h;frame.title='Ensayo · '+name;
    frame.setAttribute('sandbox','allow-scripts');
    frame.referrerPolicy='no-referrer';
    frame.style.width=w+'px';frame.style.height=h+'px';
    if(!where){frame.className='labSilent';frame.tabIndex=-1;frame.setAttribute('aria-hidden','true')}
    const result=new Promise(resolve=>{
      let t;
      const complete=(errors,proved=0)=>{
        clearTimeout(t);removeEventListener('message',listener);
        if(!where)frame.remove();
        resolve({width:w,errors,proved});
      };
      const listener=e=>{
        if(e.source!==frame.contentWindow||e.origin!=='null')return;
        if(e.data?.type==='dem.lab.ready'){
          frame.contentWindow.postMessage({type:'dem.lab.look',look:window.DEM?.rehearsal(ops),assertions},'*');return;
        }
        if(e.data?.type!=='dem.lab.report')return;
        const d=e.data;
        if(!Array.isArray(d.errors)||Math.abs(d.width-w)>1)return;
        complete(d.errors.slice(0,6).map(x=>String(x).slice(0,180)),Number.isInteger(d.proved)?d.proved:0);
      };
      addEventListener('message',listener);
      t=setTimeout(()=>complete(['Sin informe de la vista previa']),6000);
    });
    frame.src='/lab/'+key+'/index.html';
    if(where)where.replaceChildren(frame);else document.body.append(frame);
    return {frame,result};
  }
  async function test(key,update,ops=[],assertions=null){
    const checks=[];
    // Uno a la vez para mantener acotado el consumo de memoria en Android.
    for(const size of sizes){
      update?.(size[2]+' · '+size[0]+' px');
      checks.push(await frameFor(key,size,null,ops,assertions).result);
    }
    return checks;
  }
  function describe(checks){
    return checks.map(({width,errors})=>width+' px '+(errors.length?'· '+errors.join(', '):'✓')).join('  /  ');
  }
  function display(message,error=false){
    set('labStatus',message);$('labStatus').classList.toggle('labError',error);
  }
  function fit(){
    if(!selected||pane.hidden)return;
    const {frame}=selected;
    const w=Number(frame.width),h=Number(frame.height);
    const s=Math.min(canvas.clientWidth/w,canvas.clientHeight/h,1);
    frame.style.transform='translate(-50%,-50%) scale('+s+')';
  }
  function expand(on){
    pane.classList.toggle('labFull',on);
    $('labExpand').setAttribute('aria-pressed',String(on));
    $('labExpand').setAttribute('aria-label',on?'Volver a la edición':'Ampliar ensayo');
    $('labExpand').replaceChildren(icon(on?'down':'external'));
    $('labZoom').hidden=!on;
    $('labZoom').textContent='1:1';canvas.classList.remove('native');
    canvas.setAttribute('aria-label',on?'Cambiar zoom de la vista':'Ampliar la vista de ensayo');
    canvas.scrollTo(0,0);fit();
  }
  $('labExpand').onclick=()=>expand(!pane.classList.contains('labFull'));
  $('labZoom').onclick=()=>{
    const on=canvas.classList.toggle('native');
    $('labZoom').textContent=on?'Ajustar':'1:1';canvas.scrollTo(0,0);fit();
  };
  canvas.onclick=()=>pane.classList.contains('labFull')?$('labZoom').click():expand(true);
  canvas.onkeydown=e=>{if(['Enter',' '].includes(e.key)){e.preventDefault();canvas.click()}};
  document.addEventListener('keydown',e=>{if(e.key==='Escape'&&pane.classList.contains('labFull'))expand(false)});
  function hide(){
    if(pane.classList.contains('labFull'))expand(false);
    serial++;clearTimeout(timer);
    canvas.replaceChildren();pane.hidden=true;
    selected=current=null;watch.setAttribute('aria-pressed','false');
    $('editSplit').classList.remove('withLab');
  }
  async function load(n,all=false){
    if(!canWatch()||pane.hidden||n!==serial)return;
    try{
      display('Preparando la prueba…');
      const data=await api('/api/lab/preview',{path:currentFile,content:$('source').value,revision});
      if(n!==serial)return;
      current=data.preview;
      const size=sizes.find(s=>s[0]===Number(choice.value));
      selected=frameFor(current,size,canvas);
      fit();
      const check=await selected.result;
      if(n!==serial)return;
      const checks=all?await test(current,msg=>{if(n===serial)display('Probando '+msg)}):[check];
      if(n!==serial)return;
      const failed=checks.some(x=>x.errors.length);
      display(failed||all?describe(checks):'Correcto · '+size[0]+' × '+size[1]+' px',failed);
    }catch(e){if(n===serial)display(e.message,true)}
  }
  function schedule(delay=360,all=false){
    clearTimeout(timer);
    const n=++serial;
    display('Actualizando…');
    timer=setTimeout(()=>load(n,all),delay);
  }
  function changed(){
    watch.hidden=!canWatch();
    if(watch.hidden)hide();
    else if(!pane.hidden)schedule();
  }
  function open(){
    if(!canWatch())return toast('Abre un archivo actual de Studio '+DemRelease.tag(info.version)+' para ensayarlo.');
    pane.hidden=false;watch.hidden=false;watch.setAttribute('aria-pressed','true');
    $('editSplit').classList.add('withLab');schedule(0);
  }
  watch.onclick=()=>pane.hidden?open():hide();
  choice.onchange=()=>schedule(0);
  $('labClose').onclick=hide;
  $('labTest').onclick=()=>schedule(0,true);
  if(window.ResizeObserver)new ResizeObserver(fit).observe(canvas);else addEventListener('resize',fit);
  async function preflight(key,node,button){
    button.disabled=true;
    node.setAttribute('role','status');
    try{
      const checks=await test(key,m=>node.textContent='Comprobando '+m);
      const failed=checks.some(c=>c.errors.length);
      node.classList.toggle('labError',failed);
      node.textContent=describe(checks);
      if(failed){
        const label=el('label','Entiendo los fallos y quiero activar esta versión.');
        const force=el('input');force.type='checkbox';
        force.onchange=()=>button.disabled=!force.checked;
        label.prepend(force);node.append(label);
      }else button.disabled=false;
    }catch(e){node.textContent=e.message}
  }
  function offer(panel,r,decide,project=id){
    if(!['dem-studio','dem-core'].includes(project)||r.lab||(!r.rounds&&r.provider!=='Editor local')||demo||window.demSafe)return;
    if(project==='dem-core'&&info.local_approval)return;
    const core=project==='dem-core',steps=r.steps.slice(r.pending_at);
    if(!steps.length||!steps.every(s=>(['patch_file','write_file'].includes(s.tool)||(!core&&s.tool==='remove_file'&&s.label.startsWith('modules/')))&&(core?/^(src\/.*\.rs|studio\/.*\.(js|css|html))$/.test(s.label):supported(s.label))))return;
    const box=el('div',undefined,'labOffer');
    const label=el('label'),share=el('input');share.id='labRepair';share.type='checkbox';
    label.append(share,document.createTextNode('Compartir fallos y permitir hasta dos correcciones automáticas con nuevas pruebas.'));
    const run=btn('Probar en copia',async()=>{
      run.disabled=true;
      try{await decide(true,true,share.checked)}finally{run.disabled=false}
    },'labRun');
    run.id='labRun';
    share.onchange=()=>run.textContent=share.checked?'Probar y corregir':'Probar en copia';
    const note=core?'Cargo ejecutará código de la copia y de las correcciones permitidas con tus permisos de Termux. Puede descargar dependencias.':'El navegador examinará la copia en cuatro tamaños. Mantén esta pestaña abierta.';
    box.append(el('strong','Laboratorio'),el('p',note+' El original espera tu revisión.'),label,run);
    if(!core){
      const draft=panel.querySelector('button.primary');
      if(draft)draft.textContent='Guardar solo borrador';
      const fast=btn('Probar y activar',async()=>{
        if(dirty)return toast('Guarda primero los cambios que tienes en el editor.');
        fast.disabled=true;
        try{await decide(true,true,false,true)}finally{fast.disabled=false}
      },'labRun');
      fast.id='labActivate';
      const more=el('p','Al pulsar, autorizas guardar y activar este código si pasa las cuatro pruebas. El código activo accede a tu sesión y aprobaciones.','directHint');
      const toggle=share.onchange;
      share.onchange=()=>{toggle();fast.hidden=more.hidden=share.checked};
      box.append(more,fast);
    }
    if(r.accompany?.length){
       run.hidden=true;label.hidden=true;panel.querySelector('button.primary')?.remove();
       box.prepend(el('p','Esta propuesta incluye código y ajustes en vivo. Se activan juntos tras las pruebas.'));
    }
    panel.append(box);
  }
  function progress(r,block){
    const p=r.lab;
    const titles={copy:'Creando copia',cargo:'Ejecutando Cargo',browser:'Midiendo la interfaz',repair:'Preparando corrección',verified:'Pruebas superadas',saved:'Versión guardada',activated:'Versión activada'};
    const title=working(r)||['done','pending'].includes(r.status)?titles[p.phase]||'Preparando ensayo':states[r.status];
    const card=el('section',undefined,'labProgress');
    card.append(el('small','LABORATORIO  /  '+(p.attempt||1)+' DE '+(p.share?3:1)),el('strong',title));
    const track=el('div',undefined,'labTrack');
    const checks=r.steps.filter(s=>s.tool==='lab_check');
    for(let i=0;i<(p.share?3:1);i++)track.append(el('span',undefined,checks[i]?.state||''));
    card.append(track);
    if(p.tail?.length&&working(r))card.append(el('pre',p.tail.slice(-3).join('\n')));
    if(p.phase==='browser'&&working(r))card.append(el('p','Mantén abierta la pestaña que inició el ensayo.'));
    if(p.phase==='verified'&&r.status==='pending')card.append(el('small','Copia '+p.build.slice(0,10)+' · sin guardar'));
    block.append(card);
  }
  async function observe(r){
    const key=r?.lab?.preview;
    if(!key||!working(r)||r.client!==window.DEM?.client||pending||key===autoKey)return;
    pending=true;autoKey=key;
    try{
      const checks=await test(key,undefined,r.accompany||[],{style:r.css_check,clock:r.criteria?.includes('Reloj digital visible')?true:r.criteria?.includes('Retirar reloj')?false:null});
      await api('/api/lab/result',{preview:key,client:window.DEM.client,checks});
    }catch(err){autoKey='';toast(err.message)}
    finally{pending=false}
  }
  async function install(r){
    if(dirty)return toast('Guarda tus cambios antes de revisar la instalación.');
    const run=r.id,plan=await api('/api/core/install',{run});
    const info=el('pre','Destino · '+plan.target+'\n\nActual · '+plan.old+'\nNueva · '+plan.new+'\n\nCopia anterior · '+plan.backup);
    const apply=btn('Instalar para el próximo inicio',async()=>{
      apply.disabled=true;
      try{
        await api('/api/core/install',{run,confirm:plan.proof});
        closeSheet();await sync(true);toast('Instalado. Reinicia DEM desde Termux.');
      }finally{apply.disabled=false}
    },'primary');
    apply.id='confirmInstall';
    sheet('Actualizar DEM',el('p','Se guardará una copia del ejecutable en uso antes de sustituirlo. La instancia abierta seguirá con el núcleo anterior hasta que la cierres y vuelvas a iniciar DEM.'),info,apply);
  }
  return Object.freeze({hide,changed,open,preflight,offer,progress,observe,install,
    api:Object.freeze({open,close:hide,check:async()=>{
      if(!canWatch())throw Error('Abre un archivo editable de Studio.');
      const data=await api('/api/lab/preview',{path:currentFile,content:$('source').value,revision});
      return test(data.preview);
    }})
  });
})();
