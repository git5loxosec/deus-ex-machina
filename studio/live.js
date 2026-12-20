'use strict';
// La misma API declarativa sirve al motor, el panel y el código revisado del usuario.
window.DEM=(()=>{
  const previous=(!demo&&cached('dem.resume')&&cached('dem.reloadClient'))||'';
  const client=Array.from(crypto.getRandomValues(new Uint8Array(10)),x=>x.toString(16).padStart(2,'0')).join('');
  let state=null,stream=0,controller=null,selected=null,reportTimer,seen='',picking=false,hovered=null,previewLook=false;
  let baseCode='',baseCss='',baseExtension='',loadedModule='',releaseExtension=null,reloadPending=false,receipts=[],ready=false;
  const panel=$('livePanel'),box=$('liveBody'),root=document.documentElement;
  const defaultOrder=[...pages];
  const targets={dock:'.dock',chips:'.chips',shellSubmit:'#shellForm button',addPin:'#pinForm button',find:'#findForm button',memoryInfo:'#memory .scroll>p',memoryHeading:'#memory h3',fileButton:'#fileList button',header:'header',title:'#welcome h1',kicker:'#welcome .kicker',starters:'.starters',starter:'.starters button',composer:'.composer',question:'.question',answer:'.answer',identity:'.identity',receipt:'.receipt',heading:'main h2',editor:'.editor',panel:'main .page',card:'main details',bar:'main .bar',input:'main input'};
  for(const name of pages)targets['nav-'+name]='#nav [data-page="'+name+'"]';
  for(const name of pages.slice(1))targets['heading-'+name]='#'+name+' h2';
  const isNode=t=>/^node:[a-zA-Z0-9_-]{1,60}(\/[1-9][0-9]{0,3})*$/.test(t);
  function selector(t){
    if(!isNode(t))return Object.hasOwn(targets,t)?targets[t]:'#'+CSS.escape(t);
    const [anchor,...path]=t.slice(5).split('/');
    const base='#'+CSS.escape(anchor);
    const sel=base+path.map(n=>' > :nth-child('+n+')').join('');
    return ':is(header,main,nav) '+sel+':not(.review,.review *,#liveToggle,#liveToggle *,#history *,#history)';
  }
  function address(node){
    if(!node?.closest('header,main,nav')||node.closest('#history,.review,#liveToggle,dialog'))return null;
    const path=[];
    let n=node;
    while(n&&!/^[a-zA-Z0-9_-]{1,60}$/.test(n.id)){
      if(!n.parentElement||path.length>=10)return null;
      const idx=Array.prototype.indexOf.call(n.parentElement.children,n)+1;
      if(idx>4096)return null;
      path.unshift(idx);
      n=n.parentElement;
    }
    if(!n)return null;
    const key='node:'+ [n.id,...path].join('/');
    return key.length<=120&&document.querySelector(selector(key))===node?key:null;
  }
  function inventory(){
    const all=new Set(state?.targets||[]);
    if(selected)all.add(selected);
    let count=0;
    for(const n of document.querySelectorAll('header [id],main [id],nav [id]')){
      if(all.has(n.id)||n.id.startsWith('widget-')||!visible(n))continue;
      const key=address(n);
      if(key){all.add(key);if(++count>=36)break}
    }
    return [...all];
  }
  const first=t=>document.querySelector(selector(t.replace(/^#+/,'')));
  const titleDefault=first('title').textContent;
  const promptDefault=$('prompt').placeholder;
  const kickerNode=[...first('kicker').childNodes].find(n=>n.nodeType===3);
  const kickerDefault=kickerNode?.nodeValue;
  const rules=el('style');rules.id='liveRules';document.head.append(rules);
  const safe=()=>location.pathname.startsWith('/safe/')||window.demSafe;
  const visible=n=>n&&n.getClientRects().length>0&&getComputedStyle(n).visibility!=='hidden';
  const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
  const names={presence:'Presencia',terminal:'Terminal',code:'Código',preview:'Vista',memory:'Memoria'};
  const describe=t=>{
    const n=first(t);if(!n)return 'Sin elemento';
    const s=getComputedStyle(n),b=n.getBoundingClientRect();
    return Math.round(b.width)+' × '+Math.round(b.height)+' px · '+s.fontSize+' · '+s.color+' · fondo '+s.backgroundColor+' · radio '+s.borderRadius;
  };
  function screen(){
    const available=inventory().filter(t=>visible(first(t))),measured={};
    for(const k of available)measured[k]=describe(k).slice(0,205);
    return {palette_proof:DemPalette.sample(),scene_proof:DemVision.sample(),layout_proof:DemVision.layout(first),selectors:DemRuntime.inventory(),modules:DemRuntime.names(),previous,active:[baseCode,baseCss,baseExtension],painted:state?.revision||0,clock:!!visible($('dem-clock')),faults:[...window.Missions.health(),...DemRuntime.faults()],client,project:id,page,width:innerWidth,height:innerHeight,selected,visible:available,measured,event:seen,results:receipts};
  }
  // Las mediciones solo son válidas en la pestaña y el proyecto que las generaron.
  let reporting=null,reportAgain=false,leaving=false;
  const canReport=()=>!leaving&&ready&&!demo&&!safe()&&!document.hidden&&state&&!previewLook&&$('pair').hidden;
  async function feedback(){
    if(!canReport())return;
    if(reporting){reportAgain=true;return reporting}
    // Un informe en curso por pestaña: evita abortos de WebKit al recargar.
    // Cada informe conserva client y project, incluso si termina tras una navegación.
    reporting=(async()=>{
      do{
        reportAgain=false;
        if(!canReport())break;
        await api('/api/live/report',screen(),'POST',undefined,true).catch(()=>{});
      }while(reportAgain);
    })();
    try{await reporting}finally{reporting=null}
  }
  function report(){clearTimeout(reportTimer);reportTimer=setTimeout(feedback,150)}
  function hue(s){
    const [r,g,b]=[1,3,5].map(i=>parseInt(s.slice(i,i+2),16)/255),high=Math.max(r,g,b),diff=high-Math.min(r,g,b);
    if(!diff)return 0;
    return 60*(high===r?(g-b)/diff:high===g?2+(b-r)/diff:4+(r-g)/diff);
  }
  let backdrop=Promise.resolve('');
  function render(look,sample){
    DemVision.render(look);
    if(!look)return;
    for(const key of ['accent','bg','surface','light']){
      const v=look.colors[key];if(v)root.style.setProperty('--'+key,v);else root.style.removeProperty('--'+key);
    }
    const a=look.colors.accent;
    DemPalette.render(look);
    $('orb').style.filter=a&&!look.colors.secondary?'hue-rotate('+(hue(a)-18)+'deg)':'';
    document.body.dataset.motion=look.motion===false?'off':'on';
    if(look.scale)root.style.setProperty('--scale',look.scale/100);else root.style.removeProperty('--scale');
    first('title').textContent=look.texts.title??titleDefault;
    $('prompt').placeholder=look.texts.prompt??promptDefault;
    if(kickerNode)kickerNode.nodeValue=look.texts.kicker??kickerDefault;
    const order=look.order.length?look.order:defaultOrder;
    const nav=$('nav');
    if([...nav.children].filter(n=>n.dataset.page).map(n=>n.dataset.page).join()!==order.join()){
      for(const p of order){const node=first('nav-'+p);if(node)nav.append(node)}
    }
    const quick=Object.entries(look.shortcuts).map(([dest,title])=>btn(title,()=>go(dest)));
    $('shortcutBar').replaceChildren(...quick);show('shortcutBar',quick.length>0);
    for(const zone of document.querySelectorAll('.widgets[data-zone]')){
      const controls=[];
      for(const [name,w] of Object.entries(look.widgets||{})){
        if(zone.dataset.zone!==w.place)continue;
        const button=btn('',()=>{
          if(w.page)return go(w.page);
          if($('prompt').value.trim()||attachment){go('presence');toast('Conservé tu mensaje pendiente.');return}
          fillPrompt(w.prompt);
        },'widget');
        button.id='widget-'+name;
        const text=el('span');text.append(el('strong',w.title));
        if(w.detail)text.append(el('small',w.detail));
        const symbol=({memory:'memory',code:'code',terminal:'terminal',preview:'eye',presence:'voice'})[w.page]||'spark';
        button.append(icon(symbol),text,icon('arrow'));
        controls.push(button);
      }
      zone.replaceChildren(...controls);
    }
    if(selected&&!isNode(selected)&&!state?.targets.includes(selected))selected=null;
    // insertRule no crea nodos de texto. Hay que retirar también las reglas CSSOM al deshacer.
    const sheet=rules.sheet;
    while(sheet.cssRules.length)sheet.deleteRule(sheet.cssRules.length-1);
    for(const [k,style] of Object.entries(look.rules)){
      if(!state.targets.includes(k))continue;
      const i=sheet.insertRule(selector(k)+' {}',sheet.cssRules.length);
      for(const [name,value] of Object.entries(style))sheet.cssRules[i].style.setProperty(name,value,'important');
    }
    function inject(k,properties){
      if(!state.targets.includes(k))return;
      const sheet=rules.sheet;
      const i=sheet.insertRule(selector(k)+' {}',sheet.cssRules.length);
      for(const [prop,val] of Object.entries(properties))sheet.cssRules[i].style.setProperty(prop,val,'important');
    }
    const decorations={glow:{filter:'drop-shadow(0 0 9px var(--accent))'},glass:{'background-color':'#10121a90','backdrop-filter':'blur(15px)','border-color':'#ffffff47'},pulse:{animation:'demPulse 2.4s ease-in-out infinite'},spin:{animation:'demSpin 7s linear infinite'},float:{animation:'demFloat 3s ease-in-out infinite'}};
    for(const [key,value] of Object.entries(look.effects||{})){
      const decor=decorations[value];
      if(decor)inject(key,decor.animation&&(look.motion===false||reduce.matches)?decorations.glow:decor);
    }
    for(const key of look.hidden||[])inject(key,{display:'none'});
    backdrop=Universe.apply(look.scene,look.motion,sample).catch(e=>{toast(e.message);return 'Fondo sin aplicar · '+e.message.slice(0,95)});
    drawOnce();
  }
  async function perform(op){
    if(op.op==='navigate'){
      await go(op.page);return 'Vista '+names[page];
    }
    if(op.op==='open_file'){
      if(dirty)return 'Se conservó el archivo sin guardar';
      currentVersion='';await go('code');await openFile(op.path);
      return 'Abierto '+currentFile.slice(0,160)
    }
    const item=first(op.target);
    if(!visible(item))return 'Elemento fuera de la vista · '+op.target;
    if(op.op==='focus'){
      if(!item.matches('textarea,input,select,button'))return 'Sin foco disponible · '+op.target;
      item.focus();return (document.activeElement===item?'Foco · ':'Sin foco · ')+op.target;
    }
    item.scrollIntoView({block:'nearest',inline:'nearest'});
    item.classList.add('demFlash');setTimeout(()=>item.classList.remove('demFlash'),2200);
    return 'Resaltado · '+op.target;
  }
  function continueReload(){
    if(!reloadPending)return;
    if(dirty||$('prompt').value||$('command').value||$('pin').value||$('sheet').open||panel.open||sending){
      show('liveToggle');$('liveToggle').dataset.pending='true';return;
    }
    reloadPending=false;
    pauseStream();
    keep('dem.reloadClient',client);keep('dem.resume',JSON.stringify({id,page,currentFile,currentVersion,top:$('stream').scrollTop}));
    location.reload();
  }
  async function mountExtension(version){
    if(baseExtension===version||safe())return;
    const ctl=new AbortController();
    const container=el('div',undefined,'extensionRoot');
    try{
      const manifest=await import(new URL('modules.js?v='+encodeURIComponent(version),location.href).href);
      if(loadedModule&&loadedModule===manifest.base){
        DemRuntime.load(manifest.default);baseExtension=version;return;
      }
      const mod=await import(new URL('extension.js?v='+encodeURIComponent(version),location.href).href);
      if(typeof mod.mount!=='function')throw Error('Falta export function mount');
      const fn=mod.mount({root:container,ui:window.DEM.ui,signal:ctl.signal,notify:toast});
      if(fn!=null&&typeof fn!=='function')throw Error('mount solo puede devolver una función de limpieza');
      releaseExtension?.();
      releaseExtension=()=>{ctl.abort();try{fn?.()}catch{toast('Revisa la limpieza de la extensión.')}};
      $('extensions').replaceChildren(container);
      DemRuntime.load(manifest.default);
      loadedModule=manifest.base;
      baseExtension=version;
    }catch(err){
      if(inLab)window.demPreviewError=String(err.message);
      ctl.abort();toast('Extensión sin aplicar · '+err.message);
    }
  }
  async function assets(data){
    if(!baseCode){baseCode=data.code;baseCss=data.css}

    if(baseCode!==data.code){
      reloadPending=true;
      continueReload();
      if(reloadPending)toast('Interfaz lista. Guarda tus borradores y pulsa Actualizar para cargar la versión.');
    }else if(baseCss!==data.css){
      const old=document.querySelector('link[rel=stylesheet]');
      const fresh=old.cloneNode();fresh.href='studio.css?v='+data.css;
      await new Promise((resolve,reject)=>{
        fresh.onload=resolve;fresh.onerror=()=>{fresh.remove();reject(Error('Falló el nuevo estilo. La hoja anterior sigue activa.'))};
        old.after(fresh);
      });
      old.remove();baseCss=data.css;
    }
    if(baseCode===data.code)await mountExtension(data.extension);
  }
  let queue=Promise.resolve();
  function receive(data){
    const task=queue.then(()=>acceptData(data));
    queue=task.catch(()=>{});
    return task;
  }
  async function acceptData(data){
    if(state&&data.revision<state.revision)return;
    const old=state;
    state=data;await assets(data);
    const changed=!old||old.revision!==data.revision;
    if(changed){
      previewLook=false;render(data.look);
      if(panel.open)drawPanel();
    }
    if(data.event!==seen){
      receipts=[];
      for(const op of data.effects){
        try{receipts.push(await perform(op))}catch(e){receipts.push('No aplicado · '+e.message.slice(0,140))}
      }
      const result=await backdrop;
      if(result&&(!old||JSON.stringify(old.look.scene)!==JSON.stringify(data.look.scene)))receipts.push(result);
      if(old){
        if(JSON.stringify(data.look.rules)!==JSON.stringify(old.look.rules)||JSON.stringify(data.look.colors)!==JSON.stringify(old.look.colors)){
          // El estilo calculado al inicio de una transición todavía refleja la versión anterior.
          void root.offsetWidth;
          const finite=document.getAnimations?.().filter(a=>a.transitionProperty&&(a.pending||a.playState==='running'))||[];
          // En un móvil ocupado el reloj de render puede avanzar después del temporizador.
          // Esperar la transición y el siguiente cuadro sin bloquear efectos continuos.
          if(finite.length)await Promise.race([
            Promise.allSettled(finite.map(a=>a.finished)).then(()=>new Promise(resolve=>requestAnimationFrame(()=>resolve()))),
            wait(1300)
          ]);
        }
        const keys=new Set([...data.look.hidden,...old.look.hidden]);
        for(const group of ['rules','effects','texts'])for(const look of [data.look,old.look])for(const k in look[group])keys.add(k);
        for(const k of keys){
          if(receipts.length>=18)break;
          const diff=['rules','effects','texts'].some(p=>JSON.stringify(old.look[p]?.[k])!==JSON.stringify(data.look[p]?.[k]))||old.look.hidden.includes(k)!==data.look.hidden.includes(k);
          if(!diff)continue;
          const node=first(k);
          const status=!node?'sin coincidencia en el documento':data.look.hidden.includes(k)?'oculto':!visible(node)?'guardado, fuera de vista':describe(k).slice(0,120);
          const mismatch=node&&visible(node)&&!data.look.hidden.includes(k)?Missions.compare(node,data.look.rules[k],data.look.texts[k]):'';
          receipts.push((k+' · '+(mismatch||status)).slice(0,190));
        }
      }
      if(!receipts.length)receipts.push('Apariencia aplicada al documento');
      seen=data.event;
      await feedback();
    }
    badge();
    if(old&&(old.code!==data.code||old.css!==data.css||old.extension!==data.extension))await feedback();
  }
  function badge(){
    if(!state)return;
    set('liveBadge',(innerWidth<=360?'R':'STUDIO  /  R')+state.revision+'  ·  '+innerWidth+' × '+innerHeight);
  }
  async function poll(epoch){
    let retry=500;
    while(epoch===stream&&!document.hidden&&!safe()&&$('pair').hidden){
      const q=new URLSearchParams({client,project:id});
      if(state)q.set('since',state.cursor);
      try{
        controller=new AbortController();
        const data=await api('/api/live?'+q,undefined,'GET',controller.signal);
        if(epoch!==stream)return;
        if(!data.idle)await receive(data);
        else await feedback();
        retry=500;$('liveToggle').classList.remove('offline');
      }catch(e){
        if(epoch!==stream||!$('pair').hidden)return;
        $('liveToggle').classList.add('offline');await wait(retry);retry=Math.min(8000,retry*2);
      }
    }
  }
  function pauseStream(){
    ++stream;controller?.abort();clearTimeout(reportTimer);
    reportAgain=false;
  }
  function reconnect(){
    pauseStream();if(!ready||document.hidden||demo||safe())return;
    report();poll(stream);
  }
  async function start(){
    if(demo||safe()){show('liveToggle',false);return}
    ready=true;
    const data=await api('/api/live?'+new URLSearchParams({client,project:id}));
    await receive(data);await feedback();
    const restore=cached('dem.resume');keep('dem.resume','');keep('dem.reloadClient','');
    if(restore){
      try{
        const saved=JSON.parse(restore);
        if(saved.id===id){
          currentVersion=saved.currentVersion||'';
          await go(saved.page);
          if(page==='code'&&loadedFiles.some(f=>f.path===saved.currentFile))await openFile(saved.currentFile);
          if(page==='presence')$('stream').scrollTop=saved.top||0;
        }
      }catch{toast('Studio actualizado. Revisa el último archivo.')}
    }
    reconnect();
  }
  async function change(input){
    if(!state||safe()||demo)throw Error('Control en vivo no disponible en esta vista.');
    const changes=Array.isArray(input)?input:[input];
    const data=await api('/api/live',{project:id,client,base:state.revision,changes});
    await receive(data);
    return {revision:state.revision,page,look:structuredClone(state.look)};
  }
  function note(msg){if(panel.open)set('liveNotice',msg);else toast(msg)}
  function attempt(fn){return async()=>{try{await fn()}catch(e){note(e.message)}}}
  function selectTarget(k){
    selected=k;report();
    const path=selector(k);
    attach('Elemento de DEM · '+path+' · '+describe(k));
    fillPrompt('En tu interfaz, junto a '+path+' ');
  }
  function capture(e){
    const n=e.target;
    if(!picking||n.closest('#livePicking'))return;
    const choices=state.targets.map(k=>[k,n.closest(selector(k))]).filter(([,v])=>v);
    choices.sort((a,b)=>a[1]===b[1]?0:a[1].contains(b[1])?1:-1);
    let target=choices[0];
    const actual=n.closest('button,a,input,select,textarea')||n;
    if(!target||target[1]!==actual){
      const key=address(actual);
      if(key)target=[key,actual];
    }
    if(e.type==='pointerover'){
      hovered?.classList.remove('demHover');hovered=target?.[1];hovered?.classList.add('demHover');return;
    }
    e.preventDefault();e.stopImmediatePropagation();
    if(!target){toast('Elige un componente del Studio.');return}
    pick(false);selectTarget(target[0]);
  }
  function pick(on){
    if(on)panel.close();
    picking=on;document.body.classList.toggle('demPicking',on);show('livePicking',on);
    hovered?.classList.remove('demHover');
  }
  document.addEventListener('click',capture,true);document.addEventListener('pointerover',capture,true);
  document.addEventListener('keydown',e=>{if(e.key==='Escape'&&picking)pick(false)});
  $('cancelPick').onclick=()=>pick(false);
  function drawSource(){
    const studio=item('studio','Editar la interfaz','HTML, CSS y JavaScript de Studio',async()=>{panel.close();if(id!=='dem-studio')await switchTo('dem-studio');if(id==='dem-studio')await go('code')});
    const extension=item('spark','Programar una función','Abrir extension.js y cambiar el comportamiento en vivo',async()=>{
      panel.close();
      if(id!=='dem-studio')await switchTo('dem-studio');
      if(id!=='dem-studio'||dirty)return;
      currentVersion='';await go('code');
      if(loadedFiles.some(f=>f.path==='extension.js'))await openFile('extension.js');
      else toast('Borrador antiguo. Revisa la actualización de Studio en la guía.');
    });
    const apply=item('check','Activar versión','Revisar diferencias con la interfaz activa',()=>{panel.close();review()});
    const core=item('code','Mejorar el núcleo','Editar el código de DEM y ejecutar sus pruebas',async()=>{
      if(!canDiscard())return;
      const data=await api('/api/source',{});dirty=false;panel.close();await switchTo(data.project.id);await go('code');
    });
    const rollback=item('undo','Volver al código anterior','Revisar y recuperar la última interfaz activa',()=>{panel.close();review(null)});
    const launch=item('spark','Laboratorio','Escribir y probar en móvil, tablet y PC',async()=>{
      panel.close();
      if(id!=='dem-studio')await switchTo('dem-studio');
      if(id!=='dem-studio')return;
      if(currentVersion){currentVersion='';clearEditor()}
      await go('code');window.Lab?.open();
    });
    if(info.studio_legacy){
      const update=item('refresh','Actualizar borrador a '+DemRelease.tag(info.version),'Conservar la copia personalizada en el historial y preparar el código nuevo.',attempt(async()=>{
        if(dirty||$('command').value)throw Error('Guarda primero el trabajo pendiente.');
        const message=$('prompt').value;
        const plan=await api('/api/live/base',{});
        panel.close();
        confirmAction('Actualizar Studio','Los archivos de Studio se sustituirán por los de DEM '+DemRelease.tag(info.version)+'. La copia personal quedará en la versión anterior. La memoria y los demás proyectos se conservan.',async()=>{
          const result=await api('/api/live/base',{confirm:plan.digest});
          await switchTo('dem-studio');$('prompt').value=message;grow();if(!message)await go('code');
          toast('Nueva base v'+result.version+' · copia anterior en el historial');
        },'Guardar copia y actualizar');
      }));
      update.id='upgradeStudio';box.append(update);
    }
    const mission=item('voice','Misiones','Recuperar objetivos y revisar módulos',()=>{panel.close();Missions.open()});box.append(mission);
    launch.id='labLaunch';box.append(launch,studio,extension,apply,core,rollback);
  }
  function drawPanel(){
    badge();set('liveNotice','');box.replaceChildren();
    drawSource();
  }
  function openPanel(){
    if(demo||safe()||!state){toast('Abre Studio en la sesión principal.');return}
    drawPanel();if(!panel.open)panel.showModal();panel.scrollTop=0;
  }
  async function review(v){
    if(demo||safe())return toast('Usa la sesión principal para activar código.');
    if(dirty)return toast('Guarda el código pendiente antes de activar otra versión.');
    if(v===undefined){
      const data=await api('/api/projects/dem-studio/files');
      v=data.versions[0];
      if(!v)throw Error('Guarda una versión de Studio primero.');
    }
    const plan=await api('/api/live/studio',{version:v});
    const entries=plan.changes.map(entry=>{
      const d=el('details');d.open=true;
      d.append(el('summary',entry.file),el('pre',entry.diff));return d;
    });
    const reload=plan.changes.some(x=>!['studio.css','extension.js'].includes(x.file)&&!x.file.startsWith('modules/'));
    const script=plan.changes.some(x=>x.file!=='studio.css');
    const info=el('p',(reload?'La página se recargará tras guardar los borradores.':'Se aplicará sin recargar la página.')+(script?' Este código tendrá acceso a tu sesión y a las aprobaciones. Activa solo código que hayas revisado.':''));
    const apply=btn('Activar cambios',attempt(async()=>{
      apply.disabled=true;
      try{await api('/api/live/studio',{version:v,digest:plan.digest});closeSheet();toast('Versión activada.');setTimeout(continueReload,100)}finally{apply.disabled=false}
    }),'primary');apply.id='deployLive';
    const health=el('div',undefined,'labHealth');
    sheet(v?'Studio · v'+v:'Recuperar interfaz',...(entries.length?[info,health,...entries,apply]:[el('p','Esta versión ya está activa.')]));
    if(entries.length&&plan.preview&&window.Lab)window.Lab.preflight(plan.preview,health,apply);
    else health.hidden=true;
  }
  function coreActions(){
    if(dirty)return toast('Guarda los cambios antes de probar el núcleo.');
    const children=['check','test','build'].map((m,i)=>item(['code','check','terminal'][i],['Comprobar','Ejecutar las pruebas','Compilar versión optimizada'][i],'cargo '+m+' · un trabajo',()=>{
      closeSheet();submit(':core '+m);
    }));
    children.push(item('spark','Preparar actualización','Probar, compilar y comprobar el ejecutable para instalarlo tras tu revisión.',()=>{closeSheet();submit(':core release')}));
    sheet('DEM Core',el('p','DEM solicitará aprobación antes de ejecutar Cargo. El binario activo se mantiene hasta que instales uno nuevo.'),...children);
  }
  $('liveToggle').onclick=()=>{
    if(reloadPending){continueReload();if(reloadPending)toast('Guarda los archivos y termina los mensajes abiertos primero.');return}
    openPanel();
  };
  $('codeTools').onclick=()=>id==='dem-core'?coreActions():review(currentVersion?Number(currentVersion):undefined);
  $('previewActivate').onclick=()=>review();
  panel.onclose=continueReload;
  $('sheet').addEventListener('close',continueReload);
  $('liveClose').onclick=()=>panel.close();
  document.addEventListener('visibilitychange',reconnect);
  window.addEventListener('pagehide',()=>{leaving=true;pauseStream()});
  window.addEventListener('pageshow',ev=>{leaving=false;if(ev.persisted)reconnect()});
  window.addEventListener('resize',()=>{badge();report()});
  function rehearsal(ops=[]){
    if(!state)return null;
    const look=structuredClone(state.look);
    if(look.scene.wallpaper.startsWith('photo:'))look.scene.wallpaper='none';
    for(const op of ops){
        if(op.op==='style'){
            const props=look.rules[op.target]??={};
            for(const [k,v] of Object.entries(op.css)){if(v)props[k]=v;else delete props[k]}
        }
        if(op.op==='chat_glass')look.clear_chat=!op.enabled;
        if(op.op==='scene')for(const [k,v] of Object.entries(op))if(k!=='op'&&v!=null)look.scene[k]=v;
        if(op.op==='text')look.texts[op.target]=op.value;
        if(op.op==='decorate'){
          if(op.hidden!=null)look.hidden=op.hidden?[...new Set([...look.hidden,op.target])]:look.hidden.filter(k=>k!==op.target);
          if(op.effect)look.effects[op.target]=op.effect;
        }
    }
    return {look,targets:state.targets};
  }
  async function renderTrial(data,assertions){
    if(!inLab)return;
    state=data;render(data.look);await backdrop;
    if(assertions?.clock!=null&&!!visible($('dem-clock'))!==assertions.clock)throw Error('El reloj no coincide con el objetivo');
    if(assertions?.style){
      const {target,css}=assertions.style,n=first(target);
      if(!n)throw Error('Falta el elemento · '+target);
      void n.offsetWidth;
      const effects=n.getAnimations?.().filter(a=>a.transitionProperty)||[];
      if(effects.length)await Promise.race([Promise.allSettled(effects.map(a=>a.finished)),wait(550)]);
      const issue=Missions.compare(n,css);
      if(issue)throw Error(target+' · '+issue);
    }
  }
  return Object.freeze({pick:()=>pick(true),client,start,report,feedback,rehearsal,renderTrial,lab:window.Lab?.api,preview:()=>demo&&mountExtension('preview'),reconnect,review,panel:openPanel,
    ui:Object.freeze({apply:change,address,inspect:t=>{
      const data=screen();
      if(!t)return data;
      const key=t.replace(/^#+/,'');
      if(!isNode(key)&&!state?.targets.includes(key))throw Error('Elemento desconocido');
      return {target:key,page,visible:!!visible(first(key)),measured:data.measured[key]||describe(key),css:structuredClone(state.look.rules[key]||{})};
    },undo:()=>change({op:'undo'}),redo:()=>change({op:'redo'}),
      scene:data=>change({...data,op:'scene'}),decorate:(target,options)=>change({...options,target,op:'decorate'}),
      widget:data=>change({...data,op:'widget'}),removeWidget:id=>change({op:'remove_widget',id}),
      navigate:page=>change({op:'navigate',page}),style:(target,css)=>change({op:'style',target,css}),
      theme:options=>change({...options,op:'theme'}),highlight:target=>change({op:'highlight',target})})
  });
})();
connect();
