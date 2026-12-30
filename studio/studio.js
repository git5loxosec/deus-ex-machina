'use strict';
const $=id=>document.getElementById(id);
const icons={
 plug:'M9 3v5m6-5v5M6 8h12v3a6 6 0 1 1-12 0V8Zm6 9v4',
 lock:'M12 2 4 5v6q0 7 8 11 8-4 8-11V5ZM8 12l3 3 5-6',
 live:'m12 3 9 5-9 5-9-5 9-5Zm-9 9 9 5 9-5M3 16l9 5 9-5',undo:'M8 3 3 8l5 5M3 8h11a6 6 0 0 1 0 12h-3',redo:'m16 3 5 5-5 5m5-5H10a6 6 0 0 0 0 12h3',
 folder:'M3 7V5a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7ZM3 9h18',
 down:'m6 9 6 6 6-6',up:'M12 19V5m-7 7 7-7 7 7',arrow:'M4 12h16m-7-7 7 7-7 7',plus:'M12 5v14M5 12h14',x:'m6 6 12 12M18 6 6 18',
 sliders:'M3 7h5m4 0h9M3 17h9m4 0h5M8 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M12 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0',
 spark:'M11 3c0 6-3 9-9 9 6 0 9 3 9 9 0-6 3-9 9-9-6 0-9-3-9-9ZM19 2v5m-2.5-2.5h5',
 code:'m7 6-6 6 6 6m10-12 6 6-6 6M14 4l-4 16',
 studio:'m4 16 12-12a2.8 2.8 0 0 1 4 4L8 20l-6 2 2-6ZM14 6l4 4M4 16l4 4',
 voice:'M2 11v3m4-7v10m4-14v18m4-14v10m4-12v14m4-9v4',
 terminal:'M4 5l7 7-7 7M13 19h8',
 eye:'M2 12S6 4.5 12 4.5 22 12 22 12s-4 7.5-10 7.5S2 12 2 12ZM9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
 memory:'M3 6c0-5 18-5 18 0s-18 5-18 0Zm0 0v12c0 5 18 5 18 0V6M3 12c0 5 18 5 18 0',
 pick:'M3 8V3h5m8 0h5v5M3 16v5h5m2-11 11 4-5 2-2 5-4-11Z',
 refresh:'M20.5 10A8.5 8.5 0 1 0 18 18m3-14v6h-6',
 external:'M14 3h7v7M10 14 21 3M9 5H4a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-5',
 trash:'M3 6h18M9 6V3h6v3M5 6l1.3 15h11.4L19 6M10 10v7m4-7v7',
 search:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6',stop:'M6 6h12v12H6Z',
 check:'m4 12 5 5L20 6',pin:'m9 3 12 12M11 5l-6 7-3 1 9 9 1-3 7-6M3 21l4-4'
};
function icon(name){
  const node=document.createElement('i');
  node.innerHTML='<svg aria-hidden="true" viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="'+icons[name]+'"/></svg>';
  return node;
}
for(const i of document.querySelectorAll('[data-i]'))i.append(icon(i.dataset.i).firstChild);
const el=(tag,text,cls)=>{const n=document.createElement(tag);if(text!==undefined)n.textContent=text;if(cls)n.className=cls;return n};
const btn=(text,fn,cls)=>{const b=el('button',text,cls);b.type='button';b.onclick=fn;return b};
const set=(id,text)=>$(id).textContent=text;
const show=(id,on=true)=>$(id).hidden=!on;
function row(...items){const r=el('div',undefined,'row');r.append(...items);return r}
let toastTimer;
function toast(msg){
  clearTimeout(toastTimer);set('toast',msg);show('toast');
  if($('sheet').open)$('sheet').append($('toast'));else document.body.append($('toast'));
  toastTimer=setTimeout(()=>show('toast',false),3900);
}
window.addEventListener('unhandledrejection',e=>{e.preventDefault();toast(e.reason.message||'No se completó la operación')});
const inLab=location.pathname.startsWith('/lab/');
const demo=inLab||location.pathname.startsWith('/view/');
const fragment=new URLSearchParams(location.hash.slice(1));
const cached=k=>{try{return sessionStorage.getItem(k)}catch{return null}};
function keep(k,v){try{sessionStorage.setItem(k,v)}catch{}}
let sessionKey=demo?'':fragment.get('key')||cached('dem.link');
let id=demo?'dem-studio':fragment.get('project')||cached('dem.project')||'principal';
if(!/^[a-z0-9-]{1,48}$/.test(id))id='principal';
if(!demo && location.hash)history.replaceState(null,'',location.pathname);
let info={},proj={},runs=[],pins=[],page='presence',previewKey='',attachment='',focusElement=null;
let active=false,pending=false,sending=false,connecting=false,generation=0,pollId,signature='',inspect=false,loadedFiles=[],versions=[],currentFile='',currentVersion='',revision='',saved='',dirty=false;
const P=(path,project=id)=>'/api/projects/'+project+path;
const studioProject='dem-studio';
const studioLane=el('div');
studioLane.id='studio-task-lane';
$('timeline').after(studioLane);
let studioTask=null,studioSignature='';
const pendingStudio=()=>studioTask&&(working(studioTask)||studioTask.status==='pending');
async function syncStudio(project,signal){
  const key=cached('dem.studioTask.'+project);
  if(project===studioProject||!key)return null;
  return api(P('/studio-task/'+encodeURIComponent(key),project),undefined,'GET',signal)
    .catch(()=>id===project?studioTask:null);
}
function placeStudioTask(){
  const timeline=$('timeline');
  const after=cached('dem.studioAfter.'+id);
  const previous=Array.from($('history').children).find(node=>node.dataset.task===after);
  if(!studioTask||!runs.length||pendingStudio())timeline.after(studioLane);
  else if(previous)previous.after(studioLane);
  else timeline.before(studioLane);
}
function paintStudio(task){
  studioTask=task;
  const sig=JSON.stringify(task);
  if(sig===studioSignature)return;
  studioSignature=sig;
  studioLane.replaceChildren();
  if(task)studioLane.append(renderRun(task,false,studioProject));
  placeStudioTask();
  show('welcome',runs.length===0&&!task);
  controls();
  if(task)down();
}
async function api(path,body,method,signal,keepalive=false){
  if(demo)throw Error('Esta es una vista previa del diseño.');
  let response;
  try{
    const payload=body instanceof Blob?body:body===undefined?undefined:JSON.stringify(body);
    const localRead=/\/state(?:\?|$)|\/intent$/.test(path);
    const deadline=AbortSignal.timeout?.(localRead?8000:65000);
    const requestSignal=signal&&deadline&&AbortSignal.any?AbortSignal.any([signal,deadline]):signal||deadline;
    const options={method:method||(body===undefined?'GET':'POST'),headers:{'Authorization':['Bearer',sessionKey].join(' '),'Content-Type':body instanceof Blob?'application/octet-stream':'application/json'},body:payload,cache:'no-store',redirect:'error',signal:requestSignal};
    // Los informes pequeños pueden finalizar durante una recarga sin abortar la conexión.
    if(keepalive&&typeof payload==='string'&&new TextEncoder().encode(payload).byteLength<=60000)options.keepalive=true;
    response=await fetch(path,options);
  }catch{throw Error('Sin conexión. Revisa que DEM siga abierto en Termux.')}
  if(response.status===423){location.replace('/');throw Error('Sesión suspendida.')}
  if(response.status===401){show('pair');set('reason','La sesión cambió. Usa el nuevo enlace de Termux.');clearTimeout(pollId);throw Error('Conecta la sesión actual.')}
  let data;
  try{data=await response.json()}catch{throw Error('Revisa los datos enviados · HTTP '+response.status)}
  if(!response.ok||data.ok===false)throw Error(data.error||'No se pudo completar');
  return data;
}
const settingsModules=el('div');
settingsModules.id='settings-modules';
settingsModules.hidden=true;
$('sheetBody').before(settingsModules);
function sheet(title,...children){
  settingsModules.hidden=true;
  set('sheetTitle',title);$('sheetBody').replaceChildren(...children);
  if(!$('sheet').open)$('sheet').showModal();
  $('sheet').scrollTop=0;
}
function closeSheet(){$('sheet').close()}
$('close').onclick=closeSheet;
$('sheet').onclick=e=>{if(e.target===$('sheet')&&e.clientY<$('sheet').getBoundingClientRect().top)closeSheet()};
function item(symbol,title,sub,fn){
  const b=btn('',fn,'item'),s=el('span');
  s.append(el('strong',title),el('small',sub));b.append(icon(symbol),s,icon('arrow'));return b;
}
function form(label,placeholder,ok,action,value=''){
  const f=el('form'),x=el('input'),submit=el('button',ok,'primary');
  x.required=true;x.value=value;x.placeholder=placeholder;x.setAttribute('aria-label',label);x.autocapitalize='off';x.spellcheck=false;
  f.className='line';f.append(x,submit);
  f.onsubmit=async e=>{e.preventDefault();if(x.value.trim()){submit.disabled=true;try{await action(x.value.trim())}finally{submit.disabled=false}}};
  return f;
}
function confirmAction(title,desc,action,yes='Confirmar'){
  sheet(title,el('p',desc),btn(yes,async e=>{e.currentTarget.disabled=true;try{await action();closeSheet()}catch(err){closeSheet();toast(err.message)}},'danger'),btn('Volver',closeSheet,'secondary'));
}
const pages=['presence','terminal','code','preview','memory'];
const down=()=>{$('stream').scrollTop=$('stream').scrollHeight};
function resetSelection(){attachment='';show('attachment',false)}
function attach(s){attachment=s;$('attachment').querySelector('span').textContent=s;show('attachment')}
function fillPrompt(text){go('presence');$('prompt').value=text;grow();$('prompt').focus()}
async function go(dest){
  if(!pages.includes(dest))return;
  if(demo && dest!=='presence'){toast('Diseño en vista previa');return}
  if(page!==dest){window.DemVoice?.stop();show('toast',false)}
  if(page==='preview' && dest!=='preview'){$('frame').src='about:blank';inspect=false;}
  if(dest!=='code')window.Lab?.hide();
  page=dest;
  document.querySelectorAll('#nav [data-page]').forEach(b=>{
    const on=b.dataset.page===page;
    b.classList.toggle('active',on);if(on)b.setAttribute('aria-current','page');else b.removeAttribute('aria-current');
  });
  for(const p of pages)show(p,p===page);
  if(page==='presence'){down();drawOnce()}
  if(page==='memory'&&$('journal').open)await journalLoad();
  if(page==='code')await listFiles();
  if(page==='preview')await loadPreview();
  if(page==='terminal')$('console').scrollTop=$('console').scrollHeight;
  controls();
  window.DEM?.report();
  document.dispatchEvent(new CustomEvent('dem:view',{detail:{page,project:id}}));
}
document.querySelectorAll('[data-page]').forEach(b=>b.onclick=()=>go(b.dataset.page));
$('brand').onclick=async()=>{
  await go('presence');
  if(runs.length&&!pending&&!active){
    show('timeline',false);show('welcome');show('resumeChat');$('stream').scrollTop=0;drawOnce();
  }
};
$('resumeChat').onclick=()=>{show('welcome',false);show('timeline');down();window.DEM?.report()};
$('unpick').onclick=resetSelection;
function clearEditor(){
  openSerial++;saveSerial++;saving=false;
  window.Lab?.hide();
  currentFile=currentVersion=revision=saved='';dirty=false;loadedFiles=[];versions=[];show('editor',false);show('codeEmpty');$('source').value='';$('fileList').replaceChildren();
}
function canDiscard(){return !dirty||confirm('¿Descartar los cambios sin guardar de '+currentFile+'?')}
async function switchTo(target,submitted=false,restore=true){
  if(!canDiscard())return;
  window.DemVoice?.stop();
  window.DemAndroid?.release();
  window.DemProgress?.leave(id,submitted);
  closeSheet();cancelState();generation++;
  id=target;keep('dem.project',id);
  runs=[];pins=[];DemHistory.reset();signature='';taskCursor='';active=false;pending=false;paintStudio(null);
  $('history').replaceChildren();$('console').replaceChildren();$('matches').replaceChildren();
  resetStudy();resetJournal();$('term').value=$('pin').value=$('prompt').value=$('command').value='';
  clearEditor();resetSelection();window.DemProgress?.enter(id,restore);await go('presence');
  await sync(true);
  window.DEM?.reconnect();window.Missions?.entered();
}
async function projects(){
  if(window.Agenda)return Agenda.openProjects();
  const data=await api('/api/projects');
  const input=form('Nombre','Nuevo proyecto','Crear',async name=>{const x=await api('/api/projects',{name});await switchTo(x.project.id)});
  sheet('Proyectos',input,...data.projects.map(p=>item(p.id===id?'check':p.id==='dem-studio'?'studio':'folder',p.name,p.id==='dem-studio'?'Interfaz editable de DEM':p.description||p.id,()=>switchTo(p.id))));
}
$('switch').onclick=projects;
function modelSetup(){
  sheet('Conectar inteligencia',el('p','Para programar esta petición en lenguaje natural, conecta un modelo. También puedes darme el código con :modulo. Prueba sin conexión «Crea un botón “Pulso” antes de Enviar que cuente los toques».'),
    el('h3','Gemini'),el('p','En la terminal de DEM escribe el comando. Después introduce la clave en el campo oculto.'),
    el('pre',':api set'),
    el('h3','Más proveedores'),el('p','Para usar DeepSeek, MiMo, OpenAI u Ollama local, edita ~/.config/dem/config.toml y reinicia DEM. Las consultas incluyen contexto del proyecto y pueden incluir archivos leídos por el modelo.'),
    btn('Actualizar estado',async()=>{await sync(true);closeSheet()},'secondary'));
}
$('modelStatus').onclick=()=>info.providers?.length?settings():modelSetup();
function hceStatusRows(status, modelHold) {
  if(status?.schema!==1)return [];
  const routing = status.routing==='eligible'?'Enrutamiento adaptativo habilitado':
    status.routing==='explicit_mode'?'No interviene en el modo de modelo elegido':'Enrutamiento adaptativo desactivado';
  const policy = status.local_only===true?'Solo proveedores locales por política':'Modo local estricto desactivado';
  const rows=[modelHold===true?'Modelos en pausa por protección':routing,policy];
  if(status.routing!=='eligible')return rows;
  const reserve=value=>value==='sufficient'?'reserva de RAM suficiente':
    value==='below_reserve'?'por debajo de la reserva de RAM':'reserva de RAM sin lectura';
  const s1=status.s1==='qualified_at_launch'?'S1: calibración aceptada al iniciar':
    status.s1==='configured'?'S1: configurado, sin calibración acreditada en este inicio':'S1: no configurado';
  const s2=status.s2==='qualified_at_launch'?'S2: selección automática calibrada al iniciar':
    status.s2==='managed'?'S2: inicio administrado, sin selección automática acreditada':'S2: sin estado administrado';
  const memory=Number.isSafeInteger(status.available_mib)&&status.available_mib>=0?
    'RAM disponible del sistema: '+status.available_mib+' MiB':'RAM disponible del sistema: sin lectura';
  const gateway=status.gateway_preferred==='deepseek-ai/DeepSeek-V4.1-Flash'?
    ['Preferencia remota: '+status.gateway_preferred+(status.gateway_preferred_state==='explicit_billing_enabled'?' · proveedor configurado con autorización de facturación':' · costo cero no acreditado, sin activar'),(status.gateway_openrouter_state==='free_routing_configured'?'OpenRouter: enrutamiento gratuito configurado, sin verificar respuesta':'OpenRouter: contexto no autorizado; diagnóstico separado disponible')]: [];
  return [...rows,memory,s1+' · '+reserve(status.s1_reserve),s2+' · '+reserve(status.local_reserve),...gateway,
    'Estado al consultar Ajustes. No comprueba que los modelos respondan.'];
}
async function settings(){
  const data=demo?{...info,uptime:0,tasks:0,providers:[]}:await api('/api/info');
  const opts=[el('p',DemRelease.label(data.version)+' · '+Math.floor(data.uptime/60)+' min · '+(data.rss_kb?(data.rss_kb/1024).toFixed(1)+' MiB':'RAM sin datos')+' · '+data.tasks+' tareas activas'),
    item('voice','Misiones','Retomar objetivos y automatizar cambios de pantalla',Missions.open),
    item('code','Código y versiones','Probar cambios de Studio y del núcleo',()=>{closeSheet();DEM.panel('source')}),
    item('spark','Modelos',data.providers.join(' / ')||'Configurar proveedor',modelSetup),
    item('plug','Plugins','Google, Microsoft, GitHub y Maps',()=>DemPlugins.open()),
    item('folder',proj.name,'Nombre, descripción, etiquetas y publicación',projectOptions),
    item('studio','Personalizar Studio','Editar HTML, estilos y comportamiento',()=>switchTo('dem-studio')),
    item('code','Código de DEM','Abrir una copia editable del núcleo Rust',async()=>{if(!canDiscard())return;const x=await api('/api/source',{});dirty=false;await switchTo(x.project.id);await go('code');if(x.notice)toast(x.notice)}),
    item('lock','Proteger sesión','Pausar tareas y revocar el acceso de las pestañas',()=>confirmAction('Proteger sesión','Se detendrán las tareas administradas por DEM. Los proyectos se conservan. La recuperación se hace desde Termux.',async()=>{try{await api('/api/defense/pause',{})}finally{location.replace('/')}},'Pausar y proteger')),
    item('terminal','Guía de uso','Comandos, permisos y accesos rápidos',help)];
  const hceRows = demo ? [] : hceStatusRows(data.hce, data.model_hold);
  if(hceRows.length)opts.splice(1,0,el('h3','Estado de los modelos'),...hceRows.map(line=>el('p',line)));
  if(id==='dem-core')opts.push(el('p','Para usar los cambios del núcleo, revisa la copia, ejecuta cargo test y después bash install.sh --build en el directorio del proyecto. Reinicia DEM.'));
  if(id==='dem-studio')opts.push(el('p','En Código pulsa Activar para revisar las diferencias. Usa :reset-ui para volver a la interfaz integrada.'));
  sheet('Ajustes',...opts);
  settingsModules.hidden=false;
}
$('settings').onclick=settings;
function help(){
  sheet('Atajos y permisos',
    el('p','Alt + 1…5 cambia de vista. Ctrl o ⌘ + S guarda el archivo. Ctrl o ⌘ + Enter envía el mensaje. En pantallas táctiles, Enter añade una línea.'),
    el('p','Pide el comportamiento y la ubicación. Prueba «Crea un botón “Pulso” antes de Enviar que cuente los toques».'),
    el('pre',':plugins    Servicios y conexiones\n:github rust-lang/rust    Consultar repositorio\n:drive Rust    Buscar un libro\n:maps San Juan    Buscar lugar'),
    el('pre',':biblioteca    Libros del proyecto\n:investigar tema    Buscar y contrastar fuentes'),
    el('pre',':android    Dispositivo y archivos\n:bateria    Estado de carga\n:carga tarea    Esperar al cargador\n:dictar    Borrador de voz'),
    el('pre',':agenda    Todos los proyectos\n:tareas    Plan activo\n:plan Objetivo | Paso 1 | Paso 2\n:paso    Ejecutar el siguiente paso\n:verifica 2    Comprobar el entregable'),
    el('pre',':misiones   Abrir objetivos y rutinas\n:objetivos  Listar tareas pendientes\n:rutinas    Ver automatizaciones\n:hacer Luz  Ejecutar la rutina Luz'),
    el('pre',':defensa    Estado de protección\n:proteger    Suspender sesión\n:mapa tema    Explorar archivos y símbolos\n:comandos    Ver comandos de DEM\n:ejecutar nombre\n:modulo JSON    Crear una función\n:mover nombre before #send\n:css borde #brand { color: gold }\n:quitar borde'),
    el('pre',':status   Estado y consumo\n:files    Listar archivos\n:search   Buscar en código\n:read     Leer un archivo\n:cd @     Volver al proyecto\n:continue Retomar un objetivo pendiente'),
    el('pre',':ui color #2DD4BF    Cambiar acento\n:ui deshacer         Revertir estilo\n:ui vista terminal   Abrir Terminal\n:studio tarea        Editar Studio\n:improve tarea       Mejorar el núcleo'),
    el('p','Bash se ejecuta con tus permisos reales de Termux. Revisa cada comando. La autorización caduca a los 30 minutos. Solo los cambios del editor y las herramientas de archivos cuentan con reversión automática.'),
    el('p','El enlace de esta sesión da acceso al proyecto y a las aprobaciones. No lo compartas.'));
}
function projectOptions(){
  const fields={};
  function field(k,title,value,multi=false){
    const l=el('label',title),x=el(multi?'textarea':'input');x.value=value||'';fields[k]=x;l.append(x);return l;
  }
  const parts=[field('name','Nombre',proj.name),field('description','Descripción',proj.description,true),field('category','Categoría',proj.category),field('tags','Etiquetas separadas por comas',proj.tags.join(', '))];
  const picture=el('input');picture.type='file';picture.accept='image/*';
  let avatar=proj.avatar;
  picture.onchange=async()=>{if(!picture.files[0])return;const image=await createImageBitmap(picture.files[0]);const c=el('canvas');c.width=c.height=96;c.getContext('2d').drawImage(image,0,0,96,96);image.close();avatar=c.toDataURL('image/jpeg',.85)};
  parts.push(el('small','Avatar del proyecto'),picture,btn('Guardar datos',async()=>{
    const b={...proj,avatar};for(const k of Object.keys(fields))b[k]=fields[k].value.trim();
    b.tags=b.tags.split(',').map(t=>t.trim()).filter(Boolean);
    await api(P('/meta'),b);closeSheet();await sync(true);toast('Proyecto actualizado');
  },'primary'));
  if(id!=='dem-studio'){
    const published=proj.status==='published';
    if(published)parts.push(el('p',location.origin+'/p/'+id+'/'));
    parts.push(btn(published?'Dejar de publicar':'Publicar en este dispositivo',()=>confirmAction('Publicación local',published?'La dirección local dejará de estar disponible.':'Todos los archivos visibles del proyecto estarán disponibles sin clave en el servidor de este dispositivo.',async()=>{await api(P('/publish'),{});await sync(true)}),'secondary'));
    if(id!=='principal')parts.push(btn('Eliminar proyecto',()=>confirmAction('Eliminar '+proj.name,'Se perderán sus archivos, versiones y memoria.',async()=>{await api(P(''),undefined,'DELETE');window.DemProgress?.forget(id);dirty=false;await switchTo('principal',true)},'Eliminar'),'danger'));
  }
  sheet('Proyecto',...parts);
}
function bilingualSheet(){
  const project=id,gen=generation;
  const first=el('textarea'),second=el('textarea'),notice=el('p','');
  const label=(title,x)=>{
    const l=el('label',title);
    x.rows=3;x.maxLength=4096;x.lang='es';x.spellcheck=false;
    l.append(x);return l;
  };
  notice.setAttribute('role','status');
  const send=async pair=>{
    if(id!==project||generation!==gen){closeSheet();toast('El proyecto cambió.');return}
    const a=first.value.trim(),b=second.value.trim();
    if(!a||pair&&!b){notice.textContent='Completa '+(pair?'las dos frases.':'la primera frase.');(!a?first:second).focus();return}
    if([a,...(pair?[b]:[])].some(s=>new TextEncoder().encode(s).length>4096)){notice.textContent='Cada frase admite hasta 4096 bytes.';return}
    if(pair&&/[«»]/.test(a+b)){notice.textContent='Usa comillas rectas dentro de las frases.';return}
    if(active||pending||sending||connecting){notice.textContent='Espera a que termine la tarea actual.';return}
    const query=pair?'Compara «'+a+'» y «'+b+'»':'Traduce al inglés: '+a;
    compare.disabled=translate.disabled=true;
    try{
      if(await submit(query)&&notice.isConnected)closeSheet();
    }catch(e){notice.textContent=e.message}
    finally{compare.disabled=translate.disabled=false}
  };
  const compare=btn('Comparar',()=>send(true),'primary');
  const translate=btn('Traducir la primera',()=>send(false),'secondary');
  sheet('Comparar y traducir',el('p','DEM compara en español y consulta la traducción al inglés si hay dudas. El análisis es local y se guarda en el chat de este proyecto.'),
    label('Primera frase',first),label('Segunda frase',second),row(compare,translate),notice);
  first.focus();
}
$('plus').onclick=()=>sheet('Acciones rápidas',
  ...(info.nx_bilingual?[item('spark','Comparar y traducir','Español e inglés · local',bilingualSheet)]:[]),
  item('pick','Señalar en DEM','Indica a DEM dónde quieres el cambio',()=>{closeSheet();DEM.pick()}),
  item('voice','Android y archivos','Energía, dictado, avisos y entregables',()=>DemAndroid.open()),
  item('plug','Plugins','Google, Microsoft, GitHub y Maps',()=>DemPlugins.open()),
  item('folder','Cambiar proyecto','Crear o abrir un espacio',projects),
  item('pin','Fijar una nota','Mantener una preferencia en contexto',()=>{closeSheet();go('memory');$('pin').focus()}),
  item('pick','Elegir un elemento','Seleccionar en la vista previa',()=>{closeSheet();inspect=true;go('preview')}),
  item('terminal','Estado de DEM','Consultar datos locales sin usar IA',()=>{closeSheet();submit(':status')}));
$('startStudio').onclick=()=>id==='dem-studio'?go('code'):switchTo('dem-studio');
$('startFiles').onclick=()=>go('code');
function startBuild(){
  if(info.providers.length)fillPrompt('Crea una página web adaptable a móvil, tablet y PC para ');
  else newFile('index.html');
}
$('startBuild').onclick=$('toBuilder').onclick=startBuild;
$('mode').onchange=async()=>{const value=$('mode').value;try{info=await api('/api/mode',{mode:value});toast('Estrategia actualizada')}catch(e){$('mode').value=info.mode;throw e}};

const states={archived:'Archivada',partial:'Resultado parcial',waiting:'Falta tu respuesta',staged:'En la copia',planning:'Interpretando',pending:'Por aprobar',running:'Ejecutando',verifying:'Verificando',done:'Completada',rejected:'Descartada',failed:'Error',interrupted:'Interrumpida',expired:'Caducada',stopped:'Detenida',skipped:'Omitido'};
const labels={lab_check:'Laboratorio',ui_inspect:'Inspeccionar',ui_apply:'Interfaz',core_check:'Validar núcleo',run_shell:'Bash',read_file:'Leer',write_file:'Escribir',patch_file:'Editar',remove_file:'Eliminar',cd:'Directorio',list_dir:'Explorar',search:'Buscar',check:'Verificar'};
const working=r=>['planning','running','verifying'].includes(r?.status);
function controls(){
  const last=pendingStudio()?studioTask:runs.at(-1);
  active=working(last);pending=last?.status==='pending';
  document.body.classList.toggle('reviewing',pending);
  $('send').disabled=sending||connecting;
  $('send').replaceChildren(icon(active?'stop':pending?'check':'up'));
  $('send').setAttribute('aria-label',active?'Detener tarea':pending?'Revisar plan':'Enviar tarea');
  $('command').disabled=connecting||sending||active||pending;
  show('taskBadge',(active||pending)&&page!=='presence');
  set('seeTask',pending?'Revisar plan':states[last?.status]||'');
  $('saveFile').disabled=saving||!dirty||!!currentVersion||active||pending;
}
$('seeTask').onclick=()=>go('presence');
function review(r,node,project=id){
  const panel=el('div',undefined,'review');
  panel.append(el('p','Revisa los pasos pendientes. Tu aprobación se aplica una sola vez y caduca a los 30 minutos.'));
  const share=el('input');share.type='checkbox';
  if(r.rounds>0&&['run_shell','core_check'].includes(r.steps.at(-1)?.tool)){
    const label=el('label');label.append(share,' Compartir esta salida con el modelo para continuar');panel.append(label);
  }
  async function decide(yes,lab=false,consent=false,activate=false){
    if(sending)return;
    sending=true;controls();
    try{await api(P('/decision',project),{ticket:r.ticket,yes,lab,activate,share:lab?consent:share.checked,client:window.DEM?.client});await sync(true)}
    finally{sending=false;controls()}
  }
  if(r.steps.at(-1)?.tool==='run_shell')panel.append(el('code','$ '+r.steps.at(-1).label));
  if(info.local_approval&&['run_shell','core_check','cd'].includes(r.steps.at(-1)?.tool)){
    panel.append(el('strong','Revisión en Termux'),el('p','Esta interfaz usa código personalizado. Revisa la propuesta en la terminal de DEM. La decisión se reflejará aquí.'),el('pre',':use '+project+'\n:pending\n:approve '+r.ticket),btn('Descartar',()=>decide(false),'secondary'));
    node.append(panel);return
  }
  panel.append(row(btn('Descartar',()=>decide(false),'secondary'),btn(r.lab?'Guardar versión':'Aprobar',()=>decide(true),'primary')));
  window.Lab?.offer(panel,r,decide,project);
  node.append(panel);
}
function renderRun(r,resolved,project=id){
  const block=el('article',undefined,'run');
  block.dataset.task=r.id;
  if(r.reaction&&r.status==='done'&&r.rounds===0&&!r.steps.length){
    block.classList.add('reacted');
    const message=el('div',r.prompt,'question');
    const mark=el('span',r.reply,'answer done demReaction');
    const description='DEM reaccionó con '+r.reaction;
    mark.setAttribute('role','img');mark.setAttribute('aria-label',description);
    mark.title=description;
    block.append(message,mark);
    return block;
  }
  const head=el('div',undefined,'identity');
  const receipt=r.status==='done'||(r.status==='failed'&&['Sin cambios','Servicio no disponible'].includes(r.evidence));
  const status=r.status==='waiting'&&resolved?'Respondida':receipt&&r.evidence?r.evidence:states[r.status];
  head.append(icon('voice'),document.createTextNode('DEM'),el('span',status,working(r)?'working':''));
  block.append(el('div',r.prompt,'question'),head);
  const concise=r.status==='done'&&r.evidence==='Aplicado en pantalla'&&!r.lab&&!r.task_id&&
    (['scene','chat_glass'].includes(r.ui_focus)||r.goal==='Nuevo diseño del chat')&&
    r.steps.every(s=>['ui_apply','ui_inspect'].includes(s.tool));
  const infoBox=concise?el('details',undefined,'visualProof'):block;
  if(concise)infoBox.append(el('summary','Ver comprobación'));
  if(r.goal&&r.goal!=='Conversación')infoBox.append(el('div',r.goal,'goal'));
  window.DemPlan?.render(r,infoBox);
  window.Missions?.criteria(r,infoBox);
  if(r.lab)window.Lab?.progress(r,block);
  for(const s of r.steps){
    const detail=el('details'),sum=el('summary');
    sum.append(el('b',labels[s.tool]||s.tool),document.createTextNode(s.label));
    detail.open=s.state==='pending'||(s.state==='running'&&s.tool==='core_check')||(s.state==='failed'&&r.status!=='pending')||r.rounds===0;
    detail.append(sum,el('pre',s.output||states[s.state]));infoBox.append(detail);
  }
  if(r.reply){
    const answer=el('div',undefined,'answer '+r.status);
    if(concise){
      const labels=(r.criteria||[]).filter(c=>!c.includes(' · ')||c.startsWith('Intensidad')||c.startsWith('Fondo'));
      answer.textContent=r.goal==='Nuevo diseño del chat'?'Actualicé la paleta, el cuadro de texto y los botones.':
        labels.join(' · ')||'Actualicé el diseño del chat.';
      infoBox.append(el('pre',r.reply));
      block.append(answer,infoBox);
    }else{
      r.reply.split('```').forEach((s,i)=>answer.append(i%2?el('pre',s):document.createTextNode(s)));
      block.append(answer);
    }
  }
  if(r.status==='done'&&r.rounds===0&&r===runs.at(-1)){
    if(r.goal==='Live Mode'&&window.DemVoice)block.append(btn('Live Mode',()=>window.DemVoice.toggle(),'secondary'));
    if(r.goal==='Biblioteca de estudio')block.append(btn('Abrir biblioteca',()=>openStudy(''),'secondary'));
  }
  if(r.portrait && r.status==='done')DemPortrait.mount(block,r.portrait);
  if(r.status==='pending')review(r,block,project);
  if(!working(r)){
    const foot=el('div',undefined,'receipt');
    foot.append(el('span',[r.provider||'Local',r.rounds?r.rounds+(r.rounds===1?' ronda':' rondas'):'',r.elapsed_ms+' ms',new Date(r.created*1000).toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'})].filter(Boolean).join(' · ')));
    if(r.status==='done'&&(concise||r.goal==='Personalizar DEM'||r.ui_focus==='palette'||r.steps.some(s=>s.tool==='ui_apply'))){
      if(!concise)foot.append(btn('Ver inicio',()=>{$('brand').click()}));
      foot.append(btn('Deshacer',()=>submit(':ui deshacer')));
    }
    if(r.version&&r.lab?.phase==='activated'){
      if(project===id)foot.append(btn('Ver código',async()=>{await go('code');if(!dirty&&r.steps[r.pending_at])await openFile(r.steps[r.pending_at].label)}));
      foot.append(btn('Revertir',()=>DEM.review(null)));
    }else if(r.version)foot.append(project===studioProject?btn('Activar v'+r.version,()=>DEM.review(r.version)):btn('Ver v'+r.version,()=>go(id==='dem-core'?'code':'preview')));
    if(id==='dem-core'&&r===runs.at(-1)&&r.status==='done'&&window.Lab){
      if(r.package&&!r.package.backup)foot.append(btn('Revisar instalación',()=>Lab.install(r),'installButton'));
      else if(r.lab?.phase==='saved')foot.append(btn('Preparar actualización',()=>submit(':core release')));
    }
    if(r.goal==='Plan del proyecto'||r.task_id)foot.append(btn('Ver plan',()=>Agenda.board()));
    if(concise)infoBox.append(foot);
    if(r.reply)foot.append(btn('Copiar',async()=>{await navigator.clipboard.writeText(r.reply);toast('Copiado')}));
    if(project===id&&r.reply&&['done','waiting'].includes(r.status)&&!demo&&window.DemAndroid)
      foot.append(btn('Escuchar',()=>DemAndroid.open('reply',r.id)));
    if((r===runs.at(-1)||r===studioTask)&&['interrupted','expired','failed','stopped','partial'].includes(r.status)&&!r.prompt.startsWith(':'))foot.append(btn('Retomar',()=>submit(':continue '+r.id,null,project===id?null:r.id)));
    if(!concise)block.append(foot);
    window.DemProgress?.attach(r,block);
  }
  return block;
}
function paint(keepScroll=false){
  const chat=$('stream'),prevHeight=chat.scrollHeight;
  show('welcome',runs.length===0&&!studioTask);show('timeline',runs.length>0);show('resumeChat',false);window.DEM?.report();
  DemHistory.paint(runs,renderRun);
  placeStudioTask();
  const consoleEl=$('console');
  consoleEl.replaceChildren(el('p','Bash · Una orden por sesión. Usa cd para conservar el directorio. Cada orden se revisa en Presencia.'));
  for(const r of runs)for(const s of r.steps){
    if(!['run_shell','cd'].includes(s.tool))continue;
    consoleEl.append(el('b','$ '+(s.tool==='cd'?'cd ':'')+s.label),el('pre',s.output||states[s.state]));
  }
  if(keepScroll)chat.scrollTop+=chat.scrollHeight-prevHeight;
  consoleEl.scrollTop=consoleEl.scrollHeight;
  controls();if(!keepScroll)down();drawOnce();
}
function paintInfo(){
  if(info.version){
    const title=DemRelease.label(info.version)+' · Deus Ex Machina';
    if(document.title!==title)document.title=title;
  }
  set('projectName',proj.name);
  set('modelStatus',info.model_hold?'Modelos en pausa · :defensa':info.providers?.length?info.providers[0]:'Modo local · Conectar IA');
  if(info.nx_mobile?.revision===41&&!info.providers?.length&&!info.model_hold){
    const c=info.nx_mobile.counters||{};
    const n=(c.loaded||[]).length;
    set('modelStatus','Modo local · V41 · '+n+'/5');
    $('modelStatus').title='Modelos residentes · '+(c.loaded||[]).join(', ')+(c.prep_failures40?' · carga parcial':'');
  }
  $('mode').value=info.mode||'fallback';
  if(proj.avatar?.startsWith('data:image/')){
    $('switch').style.backgroundImage='url("'+proj.avatar.replace(/["\\\n]/g,'')+'")';
    $('switch').style.paddingLeft='36px';
  }else{$('switch').style.backgroundImage='';$('switch').style.paddingLeft=''}
}
function paintPins(){
  set('pinCount',pins.length+' / 16');
  $('pins').replaceChildren(...pins.map(p=>{
    const remove=btn('',async()=>{await api(P('/memory'),{op:'forget',id:p.id});await sync(true)});
    remove.setAttribute('aria-label','Quitar nota '+p.id);remove.append(icon('x'));
    const g=generation; const edit=btn('Editar',async()=>{const text=window.prompt('Actualizar nota',p.text);if(g!==generation||text===null||text.trim()===p.text)return;await api(P('/memory'),{op:'revise',id:p.id,text});if(g===generation)await sync(true)});return row(el('span',p.text),edit,remove);
  }));
}
let refreshCount=0,taskCursor='',completionWait=null;
const stateRequests=new Set();
function cancelState(){
  clearTimeout(pollId);refreshCount++;completionWait?.abort();
  for(const request of stateRequests)request.abort();
  stateRequests.clear();
}
window.addEventListener('pagehide',cancelState);
window.addEventListener('pageshow',e=>{if(e.persisted&&!document.hidden)sync(true).catch(e=>toast(e.message))});
async function waitForTask(project,g,n){
  const watch=new AbortController();
  completionWait=watch;
  let delay=0;
  try{
    await api(P('/wait',project),undefined,'GET',watch.signal);
  }catch{delay=650}
  finally{if(completionWait===watch)completionWait=null}
  if(!watch.signal.aborted&&g===generation&&n===refreshCount&&!document.hidden&&$('pair').hidden)
    pollId=setTimeout(()=>sync().catch(e=>toast(e.message)),delay);
}
async function sync(force=false){
  if(demo||!sessionKey)return;
  const g=generation,n=++refreshCount,request=new AbortController();
  completionWait?.abort();
  stateRequests.add(request);
  let received=false;
  clearTimeout(pollId);
  try{
    const project=id;
    const [data,studio]=await Promise.all([
      api(P('/state',project)+(!force&&taskCursor?'?cursor='+encodeURIComponent(taskCursor):''),undefined,'GET',request.signal),
      syncStudio(project,request.signal)
    ]);
    if(g!==generation||n!==refreshCount)return;
    received=true;
    paintStudio(studio);
    if(studio)window.Lab?.observe(studio);
    info=data.info;proj=data.project;window.Agenda?.refresh(!data.idle&&(force||taskCursor!==data.cursor)&&!working(data.runs.at(-1)||{}));if(data.idle){paintInfo();return}taskCursor=data.cursor||'';pins=data.pins;
    set('cwd',data.cwd);paintInfo();
    window.Lab?.observe(data.runs.at(-1));
    const sig=JSON.stringify([taskCursor,data.runs.at(-1)?.updated,data.runs.at(-1)?.lab?.serial,data.runs.at(-1)?.id,data.runs.at(-1)?.status,data.runs.at(-1)?.rounds,data.runs.length,pins]);
    if(force||signature!==sig){
      const last=data.runs.at(-1);
      const hasChanges=!!last?.version&&last.version!==runs.at(-1)?.version;
      const preserve=page==='presence'&&runs.length&&last?.id===runs.at(-1)?.id&&!working(runs.at(-1))&&$('stream').scrollTop+$('stream').clientHeight<$('stream').scrollHeight-50;
      runs=DemHistory.accept(data,runs);signature=sig;paint(preserve);paintPins();
      if(page==='memory'&&$('journal').open)journalLoad();
      if(hasChanges&&page==='code'&&!dirty){currentVersion='';await listFiles(true)}
      if(hasChanges&&page==='preview')await loadPreview();
    }
    show('pair',false);
    window.DemVoice?.update();
  }catch(e){
    if(!request.signal.aborted&&g===generation&&n===refreshCount)throw e;
  }finally{
    stateRequests.delete(request);
    if(g===generation&&n===refreshCount&&!document.hidden&&$('pair').hidden){
      if(active&&received)void waitForTask(working(studioTask)?studioProject:id,g,n);
      else pollId=setTimeout(()=>sync().catch(e=>toast(e.message)),active?650:pending?3500:14000);
    }
  }
}
$('older').onclick=()=>DemHistory.older().catch(e=>toast(e.message));
document.addEventListener('visibilitychange',()=>{if(document.hidden)cancelState();else if($('pair').hidden)sync().catch(e=>toast(e.message))});
window.addEventListener('online',()=>{if(!document.hidden&&$('pair').hidden)sync(true).catch(e=>toast(e.message))});
function grow(){const x=$('prompt');x.style.height='auto';x.style.height=Math.max(45,x.scrollHeight)+'px'}
$('prompt').oninput=grow;
async function submit(text,voiceActive=null,studioRun=null){
  if(!voiceActive)window.DemVoice?.stop();
  if(!text.trim()||sending||connecting)return;
  let routed=false,reaction=false;
  const sendingText=$('prompt').value,originalAttachment=attachment,originalCommand=$('command').value;
  const typed=text.trim()===sendingText.trim()||!!originalAttachment&&text.startsWith(sendingText.trim()+'\nReferencia de diseño');
  function clearSent(){
    if(typed&&($('prompt').value===sendingText&&attachment===originalAttachment||routed&&$('prompt').value===text)){
      $('prompt').value='';grow();resetSelection();
    }
  }
  if(/^:(biblioteca|estudiar|investigar|explicar|estudio)(\s|$)/i.test(text.trim())){
    if(studyBusy){toast('Ya hay una lectura en curso. Conservé tu consulta.');return}
    const [command,...rest]=text.trim().split(/\s+/);
    clearSent();
    return openStudy([':biblioteca',':estudiar'].includes(command.toLowerCase())?'':rest.join(' '),command.toLowerCase()===':explicar');
  }
  const native={':android':'status',':bateria':'battery',':batería':'battery',':camaras':'camera_info',':cámaras':'camera_info',':sensores':'sensor_info',':dictar':'dictate',':leer-agenda':'summary',':fondo-telefono':'wallpaper',':importar':'import',':exportar':'export'};
  if(text.trim().startsWith(':android ')){clearSent();return DemAndroid.open('settings')}
  if(Object.hasOwn(native,text.trim())){clearSent();return DemAndroid.open(native[text.trim()])}
  if(text.trim()===':agenda')return Agenda.navigate({kind:'projects'});
  if(text.trim()===':tareas'){clearSent();return Agenda.board()}
  if(active||pending){go('presence');toast('Resuelve primero la tarea actual.');return}
  if(!text.trim().startsWith(':')||/^:(plugins?|github|repos|issues|prs|gmail|drive|gcal|outlook|onedrive|mcal|google|maps|ruta)(?:\s|$)/i.test(text.trim())||/^:(css|js|html|editar|quitar|modulo|mover|comando|eliminar-comando|ejecutar)\s/.test(text)){
    const gen=generation;
    let action;
    sending=true;controls();
    try{action=await api(P('/intent'),{query:text})}finally{sending=false;controls()}
    if(gen!==generation||voiceActive&&!voiceActive())return;
    if(voiceActive&&(action.target!==id||!['model','direct','dialogue','local','studio','snippet','reaction'].includes(action.kind))){
      if(!$('prompt').value&&!attachment){$('prompt').value=text;grow()}
      toast('Revisa el dictado antes de abrir otro destino.');return;
    }
    if(typed&&($('prompt').value!==sendingText||attachment!==originalAttachment)){
      toast('Tu mensaje cambió. Revisa el borrador antes de enviarlo.');return;
    }
    if(['projects','newProject','openProject'].includes(action.kind)){
      if(attachment){toast('Quita la selección antes de cambiar de proyecto.');return}
      return Agenda.navigate(action);
    }
    reaction=action.kind==='reaction';
    if(['plugin','study'].includes(action.kind)){
      if(action.target!==id){
        if(attachment){toast('Quita la selección antes de cambiar de proyecto.');return}
        await switchTo(action.target,true);
        if(id!==action.target)return;
      }else{
        if(action.kind==='study'&&studyBusy){toast('Ya hay una lectura en curso. Conservé tu consulta.');return}
        clearSent();
      }
      return action.kind==='plugin'?DemPlugins.open(action.request):openStudy(action.q);
    }
    if(action.kind==='android'){clearSent();return DemAndroid.open(action.op)}
    if(action.task)text=action.task;
    if(action.kind==='photo'){$('prompt').value='';grow();resetSelection();Universe.choose();return}
    if(['model','studio','core'].includes(action.kind)&&!info.providers.length){modelSetup();return}
    if(action.target==='dem-studio'&&info.studio_legacy&&['studio','snippet'].includes(action.kind)){
      DEM.panel('source');set('liveNotice','Tu borrador es de una versión anterior. Actualiza la base para usar el laboratorio. Conservaré tu mensaje.');return;
    }
    if(action.target!==id&&!(action.target===studioProject&&['studio','snippet'].includes(action.kind))){
      if(!canDiscard())return;
      if(action.target==='dem-core')await api('/api/source',{});
      routed=true;dirty=false;await switchTo(action.target,true,false);
      if(id!==action.target||$('prompt').value.trim())return;
      $('prompt').value=text;grow();
      if(active||pending){toast('Hay una tarea pendiente en el destino. Conservé tu mensaje.');return}
      if(action.task)toast('Proyecto · '+id);
      else toast(action.target==='dem-core'?'Destino · DEM Core':'Destino · DEM Studio');
    }
  }
  if(text.startsWith(':remember ')){
    const g=generation;sending=true;controls();
    try{
      await api(P('/memory'),{op:'pin',text:text.slice(10)});
      if(g!==generation)return;
      clearSent();await sync(true);
      if(g===generation)await go('memory');
    }finally{sending=false;controls()}
    return;
  }
  if(text.startsWith(':improve ')||text.startsWith(':studio ')){
    const goal=text.slice(text.indexOf(' ')+1).trim();if(!goal)return;
    if(text.startsWith(':improve ')){
      if(!canDiscard())return;
      if(!info.providers.length){modelSetup();return}
      const destination=(await api('/api/source',{})).project.id;
      if(id!==destination){dirty=false;await switchTo(destination,true,false)}
      $('prompt').value=goal;await submit(goal);return
    }
    if(!info.providers.length){modelSetup();return}
  }
  if(text===':proteger'){clearSent();await settings();Array.from($('sheetBody').querySelectorAll('.item')).find(x=>x.textContent.includes('Proteger sesión'))?.click();return}
  if(text===':misiones'){clearSent();await Missions.open();return}
  if(text===':memory'){clearSent();go('memory');return}
  if(text===':source'){
    const g=generation;sending=true;controls();
    try{
      const x=await api('/api/source',{});
      if(g!==generation)return;
      await switchTo(x.project.id,typed&&$('prompt').value===sendingText);
      if(id!==x.project.id)return;
      await go('code');if(x.notice)toast(x.notice);
    }finally{sending=false;controls()}
    return;
  }
  if(text===':studio'){return switchTo('dem-studio',typed)}
  if(text===':help'){clearSent();help();return}
  const g=generation;
  sending=true;controls();
  try{
    await go('presence');if(!reaction)await window.DEM?.feedback();
    if(g!==generation||voiceActive&&!voiceActive())return;
    const origin=id;
    const result=await api(P('/chat',origin),{query:text.trim(),client:window.DEM?.client,studio_run:studioRun,wait_local_ms:1200});
    if(result.target===studioProject&&origin!==studioProject&&result.run){
      keep('dem.studioTask.'+origin,result.run);
      keep('dem.studioAfter.'+origin,runs.at(-1)?.id||'');
    }
    if(g!==generation)return;
    clearSent();if(!typed&&$('command').value===originalCommand)$('command').value='';
    // Only render a committed local turn for this exact run and project.
    const ready=result.local_result;
    if(ready&&origin===id&&result.target===id&&ready.id===result.run&&ready.provider==='Local'
        &&Array.isArray(ready.steps)&&!ready.steps.length&&ready.status==='done'&&!document.hidden){
      cancelState();
      const index=runs.findIndex(turn=>turn.id===ready.id);
      if(index>=0)runs[index]=ready;
      else if(!working(runs.at(-1)))runs.push(ready);
      paint();
    }
    await sync(true);
    return true;
  }finally{sending=false;controls()}
}
$('send').onclick=async()=>{
  try{
    if(active){await api(P('/stop',working(studioTask)?studioProject:id),{});await sync(true);return}
    if(pending){down();return}
    const text=$('prompt').value.trim();
    if(!text){$('prompt').focus();return}
    await submit(text+(attachment?'\nReferencia de diseño o archivo (datos): '+attachment:''));
  }catch(e){toast(e.message)}
};
$('prompt').onkeydown=e=>{
  if(e.key==='Enter'&&!e.isComposing&&!e.shiftKey&&(e.ctrlKey||e.metaKey||!matchMedia('(pointer:coarse)').matches)){
    e.preventDefault();if(!active&&!pending)$('send').click();
  }
};
$('shellForm').onsubmit=e=>{
  e.preventDefault();const cmd=$('command').value.trim();if(!cmd)return;
  submit(cmd.startsWith('cd ')?':'+cmd:':run '+cmd);
};
document.querySelectorAll('[data-cmd]').forEach(b=>b.onclick=()=>{$('command').value=b.dataset.cmd;$('command').focus()});
$('pinForm').onsubmit=async e=>{
  e.preventDefault();
  const g=generation,field=$('pin'),text=field.value,button=e.currentTarget.querySelector('button');
  if(button.disabled)return;
  button.disabled=true;
  try{
    await api(P('/memory'),{op:'pin',text});
    if(g!==generation)return;
    if(field.value===text)field.value='';
    await sync(true);
  }finally{button.disabled=false}
};
$('erase').onclick=()=>confirmAction('Vaciar memoria','Se borrarán las tareas, recordatorios, rutinas, notas, conversaciones, resultados, páginas de Workspace con bloques, revisiones y relaciones, índice de libros, consultas de estudio, carpetas vinculadas, conexiones de plugins, registros de aplicación y el directorio guardado de este proyecto. Para volver a conectar tus cuentas tendrás que configurarlas de nuevo. Tus libros originales se conservarán. Se conservan archivos, versiones y copias manuales de la memoria.',async()=>{
  const g=generation,project=id;
  await api(P('/memory'),{op:'clear',confirm:'CONFIRMAR'});window.DemProgress?.forget(project);
  if(g!==generation)return;
  searchEpoch++;resetStudy();resetJournal();$('term').value='';$('matches').replaceChildren();await sync(true);
},'Vaciar');
let searchEpoch=0;
$('searchDays').onchange=()=>{searchEpoch++;$('matches').replaceChildren()};
$('findForm').onsubmit=async e=>{
  e.preventDefault();
  const g=generation,seq=++searchEpoch,days=$('searchDays').value;
  const d=await api(P('/search')+'?q='+encodeURIComponent($('term').value)+(days?'&days='+days:''));
  if(g!==generation||seq!==searchEpoch)return;
  const rows=days?d.events.map(x=>[x.seq,x.summary,x.created]):d.matches;
  $('matches').replaceChildren(...(rows.length?rows.map(([key,text,time])=>{
    const node=el('div');
    if(time)node.append(el('small',journalTime(time)));
    node.append(el('p',text),threadPanel(key));return node;
  }):[el('p',days?'No encontré registros de ese tema en este periodo.':'Sin coincidencias. Usa tres letras o más.')]));
};

let journalSection='recent',journalRequest=0;
const journalTime=value=>new Date(value*1000).toLocaleString('es',{day:'numeric',month:'short',year:'numeric',hour:'2-digit',minute:'2-digit'});
function resetJournal(){
  journalRequest++;$('journal').open=false;$('journalRows').replaceChildren();journalSection='recent';
}
function threadPanel(key){
  const g=generation,node=el('details',undefined,'thread'),content=el('div');
  let loaded=false;
  node.append(el('summary','Ver conversación'),content);
  async function load(after=0){
    const d=await api(P('/journal')+'?thread='+encodeURIComponent(key)+'&after='+after);
    if(g!==generation||!node.isConnected)return;
    content.querySelector('button')?.remove();
    for(const turn of d.items){
      const item=el('article');
      item.append(el('small',journalTime(turn.date)+' · '+(turn.state==='waiting'&&turn.resolved?'Respondida':states[turn.state]||turn.state)),
        el('b',turn.question),el('p',turn.answer));
      if(turn.evidence&&turn.state!=='waiting')item.append(el('small',turn.evidence));
      content.append(item);
    }
    if(d.more)content.append(btn('Ver siguientes',e=>{e.currentTarget.disabled=true;load(d.items.at(-1).seq)}));
    loaded=true;
  }
  node.ontoggle=()=>{if(node.open&&!loaded)load()};
  return node;
}
async function journalLoad(before=0){
  const req=++journalRequest,g=generation,list=$('journalRows'),filter=journalSection;
  for(const b of $('journalFilters').children)b.setAttribute('aria-pressed',String(b.dataset.section===filter));
  if(!before)list.replaceChildren();
  const d=await api(P('/journal')+'?section='+filter+'&before='+before);
  if(g!==generation||req!==journalRequest||!$('journal').open)return;
  list.querySelector('.older')?.remove();
  if(!d.items.length&&!before)list.append(el('p',filter==='open'?'No tienes tareas pendientes.':filter==='decisions'?'Escribe «Recuerda que…» en el chat para guardar una decisión.':'Aún no hay registros en esta sección.'));
  for(const note of d.items){
    const item=el('article',undefined,'journalEntry'),label=({decision:'Decisión',question:note.resolved?'Respondida':'Pregunta',change:'Cambio',reference:'Consulta',answer:'Respuesta'})[note.kind]||states[note.status]||'Tarea';
    item.append(el('small',label+' · '+journalTime(note.date)),el('b',note.title));
    if(note.detail&&note.kind!=='decision')item.append(el('p',note.detail));
    item.append(threadPanel(note.id));
    if(!note.resolved&&note.status==='waiting')item.append(btn('Responder',()=>{if($('prompt').value)return toast('Conservé tu mensaje.');fillPrompt(':responder '+note.id+' ')},'secondary'));
    list.append(item);
  }
  if(d.more)list.append(btn('Ver anteriores',()=>journalLoad(d.items.at(-1).seq),'secondary older'));
}
$('journal').ontoggle=()=>{if($('journal').open)journalLoad()};
for(const b of $('journalFilters').children)b.onclick=()=>{journalSection=b.dataset.section;journalLoad()};

let openSerial=0,saveSerial=0,saving=false;
async function listFiles(refresh=false){
  const g=generation,version=currentVersion;
  show('codeTools',id==='dem-studio'||id==='dem-core');
  if(id!=='dem-studio'||currentVersion)window.Lab?.hide();
  set('codeTools',id==='dem-core'?'Probar':'Activar');
  const data=await api(P('/files')+(version?'?version='+version:''));
  if(g!==generation||version!==currentVersion)return;
  loadedFiles=data.files;versions=data.versions;
  $('version').replaceChildren(new Option('Actual',''),...versions.map(v=>new Option('v'+v,v)));
  $('version').value=version;
  show('restore',!!version);show('newFile',!version);
  $('fileList').replaceChildren(...loadedFiles.map(f=>{
    const b=btn(f.path,()=>{if(f.path!==currentFile||$('editor').hidden)return openFile(f.path);$('source').focus()});b.title=f.path;b.classList.toggle('active',f.path===currentFile);return b;
  }));
  if(dirty)return;
  const entry=loadedFiles.find(f=>f.path===currentFile)||loadedFiles.find(f=>f.path==='index.html')||loadedFiles[0];
  if(entry){
    if(refresh||entry.path!==currentFile||$('editor').hidden)await openFile(entry.path);
  }else{currentFile='';show('editor',false);show('codeEmpty')}
}
function updatePosition(){
  const field=$('source'),s=field.value.substring(0,field.selectionStart);
  set('position','L '+s.split('\n').length+' · C '+(s.length-s.lastIndexOf('\n')));
}
function changeSource(){
  window.Lab?.changed();
  const value=$('source').value;
  dirty=value!==saved||revision==='new';
  set('numbers',Array.from({length:Math.min(30000,value.split('\n').length)},(_,i)=>i+1).join('\n'));
  set('fileState',currentVersion?'Solo lectura · v'+currentVersion:dirty?'Sin guardar':'Guardado');
  updatePosition();controls();
}
function editor(name,text,rev){
  openSerial++;saveSerial++;saving=false;
  currentFile=name;revision=rev;
  $('source').value=text;saved=$('source').value;$('source').readOnly=!!currentVersion;
  $('source').setSelectionRange(0,0);$('source').scrollTop=0;$('source').scrollLeft=0;
  set('filename',name);show('editor');show('codeEmpty',false);
  for(const b of $('fileList').children)b.classList.toggle('active',b.title===name);
  changeSource();
}
async function openFile(path){
  if(!canDiscard())return;
  const n=++openSerial,g=generation;
  const data=await api(P('/file')+'?path='+encodeURIComponent(path)+(currentVersion?'&version='+currentVersion:''));
  if(n===openSerial&&g===generation)editor(path,data.content,data.revision);
}
// Una lectura anterior del mismo archivo no debe escribir encima de la edición actual.
$('source').oninput=()=>{openSerial++;changeSource()};
$('source').onscroll=()=>$('numbers').scrollTop=$('source').scrollTop;
$('source').onselect=$('source').onkeyup=$('source').onclick=updatePosition;
$('version').onchange=async()=>{
  if(!canDiscard()){$('version').value=currentVersion;return}
  dirty=false;currentVersion=$('version').value;show('editor',false);await listFiles(true);
};
$('restore').onclick=()=>confirmAction('Restaurar v'+currentVersion,'Se guardará como una versión nueva. Las versiones anteriores seguirán en el historial.',async()=>{
  const data=await api(P('/restore'),{version:Number(currentVersion)});clearEditor();await listFiles(true);toast('Restaurada como v'+data.version);
},'Restaurar');
const starter='<!doctype html>\n<html lang="es">\n<head>\n  <meta charset="utf-8">\n  <meta name="viewport" content="width=device-width, initial-scale=1">\n  <title>Mi proyecto</title>\n  <style>\n    body { margin: 0; min-height: 100vh; display: grid; place-items: center; background: #101216; color: #ffe8d4; font: 1rem system-ui; text-align: center; }\n    h1 { font-size: clamp(2rem, 8vw, 6rem); letter-spacing: -.05em; }\n  </style>\n</head>\n<body>\n  <main><h1>Hola, mundo.</h1></main>\n</body>\n</html>\n';
function newFile(name=''){
  if(!canDiscard())return;
  const f=form('Ruta','Ej. css/tema.css','Crear',async path=>{
    if(!path||path.startsWith('/')||path.split('/').some(s=>!s||s.startsWith('.')))throw Error('Usa una ruta relativa y visible.');
    currentVersion='';dirty=false;await go('code');closeSheet();
    if(loadedFiles.some(f=>f.path===path)){await openFile(path);toast('Se abrió el archivo existente.');return}
    editor(path,path==='index.html'?starter:'','new');$('source').focus();
  },name);
  sheet('Nuevo archivo',f,el('p','Pulsa Guardar en el editor para crear una versión.'));
  f.querySelector('input').focus();
}
$('newFile').onclick=()=>newFile();$('createIndex').onclick=()=>newFile('index.html');
$('saveFile').onclick=async()=>{
  const g=generation,path=currentFile,field=$('source'),data=field.value;
  if(saving||!dirty||currentVersion||!path)return;
  const n=++saveSerial;saving=true;
  $('saveFile').disabled=true;field.readOnly=true;
  try{
    const result=await api(P('/file'),{path,content:data,revision});
    if(n!==saveSerial||g!==generation||path!==currentFile)return;
    dirty=false;await listFiles(true);
    if(g===generation&&path===currentFile)toast('Guardado · v'+result.version);
  }finally{if(n===saveSerial){saving=false;field.readOnly=!!currentVersion;controls()}}
};
$('askFile').onclick=()=>{
  if(dirty){toast('Guarda el archivo antes de compartir la referencia.');return}
  const x=$('source'),selection=x.value.slice(x.selectionStart,x.selectionEnd).slice(0,800);
  attach(currentFile+(selection?' · '+selection:''));fillPrompt('En '+currentFile+', ');
};
async function loadPreview(){
  if(demo)return;
  const g=generation,data=await api(P('/files'));
  if(g!==generation||page!=='preview')return;
  const exists=data.files.some(x=>x.path==='index.html');
  show('previewEmpty',!exists);show('frame',exists);show('pop',exists);show('picked',false);show('studioGuide',id==='dem-studio');
  $('inspect').disabled=!exists;$('inspect').setAttribute('aria-pressed',String(inspect));
  if(!exists)return;
  const url='/view/'+previewKey+'/'+id+'/';
  $('frame').src=url+'?q='+(inspect?'pick':'live')+'&t='+Date.now();
  $('pop').href=url;
}
$('inspect').onclick=()=>{inspect=!inspect;loadPreview();if(inspect)toast('Toca un elemento en la vista previa.')};
$('reload').onclick=loadPreview;
window.addEventListener('message',e=>{
  if(!inspect||page!=='preview'||e.source!==$('frame').contentWindow||e.data?.type!=='dem.pick')return;
  const {selector,label,style}=e.data;
  if(![selector,label,style].every(x=>typeof x==='string'))return;
  focusElement=(selector+' · '+label+' · '+style).slice(0,520);
  $('picked').querySelector('span').textContent=selector;show('picked');
});
$('askPicked').onclick=()=>{if(focusElement){attach(focusElement);fillPrompt('En el elemento seleccionado, ')}};
document.addEventListener('keydown',e=>{
  if(!$('pair').hidden||$('sheet').open||$('livePanel').open||demo)return;
  if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='s'&&page==='code'){e.preventDefault();$('saveFile').click()}
  if(e.altKey&&/^[1-5]$/.test(e.key)){e.preventDefault();go($('nav').children[Number(e.key)-1].dataset.page)}
});
window.addEventListener('beforeunload',e=>{if(dirty){e.preventDefault();e.returnValue=''}});

const canvas=$('orb'),ctx=canvas.getContext('2d'),reduce=matchMedia('(prefers-reduced-motion: reduce)');
let animation=0,prev=0;
function drawOnce(){
  cancelAnimationFrame(animation);
  if($('welcome').hidden||page!=='presence'||document.hidden||!$('pair').hidden)return;
  prev=0;animation=requestAnimationFrame(paintOrb);
}
function paintOrb(time){
  if($('welcome').hidden||page!=='presence'||document.hidden||!$('pair').hidden)return;
  if(!reduce.matches&&document.body.dataset.motion!=='off')animation=requestAnimationFrame(paintOrb);
  if(prev&&time-prev<65)return;
  prev=time;
  const w=canvas.clientWidth,h=canvas.clientHeight,d=Math.min(2,window.devicePixelRatio||1.5);
  if(!w||!h)return;
  if(canvas.width!==Math.round(w*d)||canvas.height!==Math.round(h*d)){canvas.width=Math.round(w*d);canvas.height=Math.round(h*d)}
  ctx.setTransform(d,0,0,d,0,0);ctx.clearRect(0,0,w,h);ctx.translate(w/2,h*.485);
  const t=reduce.matches?1:time*.00029,R=Math.min(h*.347,w*.31),TAU=2*Math.PI;
  const glow=ctx.createRadialGradient(0,0,0,0,0,R*1.53);
  const duo=window.DemPalette?.colors();
  const spectrum=ctx.createLinearGradient(-R*.66,-R*.65,R*.66,R*.65);
  if(duo){spectrum.addColorStop(0,duo[0]);spectrum.addColorStop(.94,duo[1])}
  glow.addColorStop(0,duo?duo[0]+'22':'#4f180d30');glow.addColorStop(.58,duo?duo[1]+'30':'#fb51142e');glow.addColorStop(1,duo?duo[1]+'00':'#a9300000');
  ctx.fillStyle=glow;ctx.fillRect(-w/2,-h/2,w,h);
  for(let j=0;j<96;j++){
    const a=j*TAU/96,r=R*1.22,delta=j%24===0?7:j%4?2:4;
    ctx.lineWidth=.8;ctx.strokeStyle=duo?duo[+!!(j%24)]+(j%24?'80':'d0'):j%24===0?'#ff845290':'#e6b39842';
    ctx.beginPath();ctx.moveTo(Math.cos(a)*r,Math.sin(a)*r);ctx.lineTo(Math.cos(a)*(r+delta),Math.sin(a)*(r+delta));ctx.stroke();
  }
  ctx.save();ctx.rotate(-.39+.09*Math.sin(t));ctx.globalCompositeOperation='lighter';
  const layers=w<380?54:68,points=146;
  for(let j=0;j<=layers;j++){
    const b=2*j/layers-1,latitude=Math.asin(b),ring=Math.cos(latitude);
    ctx.beginPath();
    for(let i=0;i<=points;i++){
      const a=TAU*i/points+t*.32;
      const wave=.064*Math.sin(3*a+4*b+t)+.041*Math.sin(5*a-3*b-t*1.5);
      const x=ring*Math.cos(a)*(1+wave),z=ring*Math.sin(a)*(1+wave);
      const y=b+ring*(.115*Math.cos(a*2+4*b+t)+.052*Math.sin(a*4-b*4+t*1.2));
      const px=x*R,py=(.875*y+.385*z)*R;
      if(!i)ctx.moveTo(px,py);else ctx.lineTo(px,py);
    }
    ctx.lineWidth=.58+Math.abs(b)*.38;
    if(duo){ctx.globalAlpha=.37+.18*Math.abs(b)+.22*Math.pow(Math.cos(4*b+t),6);ctx.strokeStyle=spectrum;ctx.stroke();continue}
    ctx.strokeStyle='rgba(255,'+Math.round(78+51*(b+1)/2)+',41,'+(.22+.14*Math.abs(b)+.18*Math.pow(Math.cos(4*b+t),6))+')';ctx.stroke();
  }
  for(let i=1;i<990;i++){
    const a=i*2.399963+t*.21, y=1-2*i/990,rad=Math.sqrt(1-y*y),z=rad*Math.sin(a),r=R*(.99+.055*Math.sin(a*4+y*4+t));
    const x=rad*Math.cos(a)*r,py=(y*.925+.26*z)*r;
    const bright=.36+.3*z+.27*Math.sin(i+t*2);
    if(duo){ctx.globalAlpha=Math.max(0,bright);ctx.fillStyle=spectrum}else ctx.fillStyle='rgba(255,155,100,'+Math.max(0,bright)+')';
    const size=i%13===0?1.8:1;
    ctx.fillRect(x,py,size,size);
  }
  ctx.restore();
}
window.addEventListener('resize',drawOnce);
document.addEventListener('visibilitychange',drawOnce);
reduce.addEventListener?.('change',drawOnce);
async function connect(){
  if(demo){
    show('liveToggle',false);window.demPreviewReady=window.DEM.preview();
    proj={name:'DEM Studio'};info={mode:'fallback',providers:['Borrador interactivo']};paintInfo();drawOnce();return;
  }
  if(!sessionKey){show('pair');return}
  if(connecting)return;
  connecting=true;controls();
  try{
    const data=await api('/api/info');
    previewKey=data.preview;window.demSafe=!!data.safe_ui;keep('dem.link',sessionKey);
    const list=await api('/api/projects');
    if(!list.projects.some(p=>p.id===id))id='principal';
    keep('dem.project',id);show('pair',false);await sync(true);await window.DEM?.start();window.Missions?.entered();
  }catch(e){show('pair');set('reason',e.message)}
  finally{connecting=false;controls()}
}
$('connect').onsubmit=e=>{
  e.preventDefault();const val=$('key').value.trim();
  sessionKey=val.match(/[#&]key=([0-9a-f]{48})/)?.[1]||val;$('key').value='';connect();
};
if(window.visualViewport){
  const fitKeyboard=()=>{
    const h=window.visualViewport.height;
    if(window.visualViewport.scale===1&&h+72<window.innerHeight)document.body.style.setProperty('--visual-height',h+'px');
    else document.body.style.removeProperty('--visual-height');
  };
  window.visualViewport.addEventListener('resize',fitKeyboard);
}

// Biblioteca. El navegador envía un libro por petición a la sesión local.
let studyJob=0,studyBusy=false,studyStop=false,studyDocs=[];
function studyLock(busy){
  studyBusy=busy;
  $('study').setAttribute('aria-busy',String(busy));
  for(const node of $('study').querySelectorAll('button,input')){
    if(node.id!=='studyStop')node.disabled=busy;
  }
}
function resetStudy(){
  studyJob++;studyStop=true;studyDocs=[];studyLock(false);
  $('study').open=false;for(const pane of $('study').querySelectorAll('details'))pane.open=false;show('studyStop',false);
  $('studyQuery').value=$('studyFiles').value=$('studyFilter').value='';
  for(const key of ['studyCount','studyAnswer','studyBooks','studyStatus','studyQuestions'])$(key).replaceChildren();
  $('studyOnline').checked=$('studyContext').checked=false;
  set('studySources','Fuentes guardadas');
}
function studyLink(url,text){
  if(!url||!url.startsWith('https://doc.rust-lang.org/stable/book/'))return el('strong',text);
  const a=el('a',text);
  a.href=url;a.target='_blank';a.rel='noopener noreferrer';return a;
}
function studyRenderBooks(){
  const list=$('studyBooks'),term=$('studyFilter').value.trim().toLocaleLowerCase();
  list.replaceChildren();
  const docs=studyDocs.filter(d=>d.title.toLocaleLowerCase().includes(term));
  for(const d of docs.slice(0,40)){
    const block=el('div',undefined,'studyDoc'),meta=el('div');
    meta.append(studyLink(d.url,d.title),el('small',d.kind.toUpperCase()+' · '+d.parts+' fragmentos · '+new Date(d.checked*1000).toLocaleDateString()));
    const remove=btn('Quitar',()=>confirmAction('Quitar del índice',d.title+' dejará de aparecer en las búsquedas. Se invalidarán las síntesis que dependan del libro. Se conserva el original. Una carpeta vinculada puede volver a incorporarlo al sincronizar.',async()=>{
      await studyRun(async(call,valid)=>{
        const next=await call({op:'remove',doc:d.id});
        if(valid()){$('studyAnswer').replaceChildren();studyCatalog(next)}
      });
    },'Quitar'));
    remove.setAttribute('aria-label','Quitar '+d.title);
    block.append(meta,remove);
    list.append(block);
  }
  if(!docs.length)list.append(el('small',term?'Sin coincidencias.':'Añade tus primeros libros para poder citar sus páginas.'));
  if(docs.length>40)list.append(el('small','Primeras 40 de '+docs.length+' fuentes. Filtra para buscar otra.'));
}
$('studyFilter').oninput=studyRenderBooks;
function studyCatalog(data){
  studyDocs=data.docs;
  $('studyOnline').checked=data.online;$('studyContext').checked=data.context;
  set('studyCount',data.docs.length+' fuentes');
  set('studySources','Fuentes guardadas · '+data.docs.length);
  studyRenderBooks();
  const history=$('studyQuestions');history.replaceChildren();
  if(!data.questions.length)return;
  const pane=el('details');
  pane.append(el('summary','Preguntas de estudio · '+data.pending+' pendientes'));
  for(const item of data.questions){
    const b=btn(item.q,()=>askStudy(item.q));
    b.prepend(el('small',item.pending?'Pendiente':'Consultar'));
    pane.append(b);
  }
  history.append(pane);
}
async function studyRun(work){
  if(studyBusy){toast('Ya hay una lectura en curso.');return}
  const turn=++studyJob,project=generation,path=P('/study');
  const valid=()=>turn===studyJob&&project===generation;
  const call=body=>api(path,body);
  studyLock(true);set('studyStatus','');
  try{await work(call,valid,path)}
  catch(e){if(valid())set('studyStatus',e.message)}
  finally{if(valid()){studyLock(false);show('studyStop',false)}}
}
$('study').ontoggle=()=>{
  if($('study').open&&!studyBusy)studyRun(async(call,valid)=>{
    const data=await call({op:'list'});if(valid())studyCatalog(data);
  });
};
$('studyOnline').onchange=()=>studyRun(async(call,valid)=>{
  const enabled=$('studyOnline').checked;
  try{const data=await call({op:'online',enabled});if(valid())studyCatalog(data)}
  catch(e){if(valid())$('studyOnline').checked=!enabled;throw e}
});
$('studyContext').onchange=()=>studyRun(async(call,valid)=>{
  const enabled=$('studyContext').checked;
  try{const data=await call({op:'context',enabled});if(valid())studyCatalog(data)}
  catch(e){if(valid())$('studyContext').checked=!enabled;throw e}
});
$('studyChoose').onclick=()=>$('studyFiles').click();
$('studyStop').onclick=()=>{studyStop=true;show('studyStop',false)};
$('studyFiles').onchange=()=>{
  const files=Array.from($('studyFiles').files);$('studyFiles').value='';
  if(!files.length)return;
  studyRun(async(call,valid,path)=>{
    studyStop=false;show('studyStop',files.length>1);
    $('studyAnswer').replaceChildren();
    let ok=0,done=0;const errors=[];
    for(const file of files){
      if(!valid()||studyStop)break;
      set('studyStatus','Leyendo '+(done+1)+' de '+files.length+' · '+file.name);
      try{
        if(file.size>64*1024*1024)throw Error('Supera 64 MiB');
        const result=await api(path+'/book?name='+encodeURIComponent(file.name),file);
        if(result.message.startsWith('Indexado'))ok++;
      }catch(e){errors.push(file.name+' · '+e.message)}
      done++;
    }
    if(!valid())return;
    const notes=[done+' de '+files.length+' procesados · '+ok+' nuevos · '+(done-ok-errors.length)+' repetido'+(done-ok-errors.length===1?'':'s')];
    if(errors.length)notes.push(errors.length+' incidencias',...errors.slice(0,8));
    set('studyStatus',notes.join('\n'));
    const data=await call({op:'list'});if(valid())studyCatalog(data);
  });
};
$('studyRefresh').onclick=()=>studyRun(async(call,valid)=>{
  $('studyAnswer').replaceChildren();
  set('studyStatus','Revisando fuentes y preguntas…');
  const res=await call({op:'refresh'});
  if(valid())set('studyStatus',res.message);
  const data=await call({op:'list'});if(valid())studyCatalog(data);
});
function askStudy(q,explain=false){
  q=q.trim();if(!q||studyBusy)return;
  $('studyQuery').value=q;
  if(explain){
    const provider=info.providers?.[0];
    if(!provider){modelSetup();return}
    sheet('Explicar con IA',el('p','Se enviará esta pregunta y hasta cuatro pasajes relevantes a '+provider+'. DEM comprobará las citas y guardará la lectura en este proyecto.'),
      btn('Enviar pasajes',()=>{closeSheet();return readStudy(q,true)},'primary'),btn('Volver',closeSheet,'secondary'));
    return;
  }
  return readStudy(q,false);
}
function readStudy(q,explain){
  return studyRun(async(call,valid)=>{
    const answers=$('studyAnswer');answers.replaceChildren();
    set('studyStatus',explain?'Comprobando las citas del modelo…':'Buscando referencias…');
    const res=await call({op:explain?'explain':'ask',q});
    if(!valid())return;
    set('studyStatus',res.summary);
    if(page==='memory'&&$('study').open)$('studyForm').scrollIntoView({block:'start'});
    if(res.explanation)answers.append(el('p',res.explanation,'studyReason'));
    if(!res.offline&&res.sources.length&&!res.explanation)answers.append(btn('Explicar con IA',()=>askStudy(q,true),'secondary'));
    res.sources.forEach((s,i)=>{
      const card=el('article'),unit=s.kind==='pdf'?'pág.':s.kind==='epub'?'sección':'bloque';
      card.append(studyLink(s.url,'['+(i+1)+'] '+s.title),el('small',unit+' '+s.location+' · '+(s.url?'consulta':'importación')+' · '+s.checked+' UTC'),el('blockquote',s.text));
      answers.append(card);
    });
    const data=await call({op:'list'});if(valid())studyCatalog(data);
  });
}
$('studyForm').onsubmit=e=>{e.preventDefault();askStudy($('studyQuery').value)};
async function openStudy(q='',explain=false){
  const g=generation;await go('memory');
  if(g!==generation)return;
  $('study').open=true;$('study').scrollIntoView({block:'start'});
  if(q)await askStudy(q,explain);
}

// Cada consulta conserva su proyecto. Las respuestas de servicios externos son texto.
window.DemPlugins=(()=>{
  const glyphs={
    gmail:'M3 19V5l9 7 9-7v14M3 5h18M3 19h18',
    drive:'M9 3h6l7 12-3 5H5l-3-5ZM9 3l7 12M5 20 15 3M2 15h20',
    gcal:'M6 5h12q2 0 2 2v12q0 2-2 2H6q-2 0-2-2V7q0-2 2-2ZM4 10h16M8 3v4m8-4v4M10 14h4l-2 4',
    outlook:'M3 6h18v13H3zM3 7l9 7 9-7M3 18l6-6m12 6-6-6',
    onedrive:'M6 19a4 4 0 0 1-1-8 7 7 0 0 1 13 0 4 4 0 0 1 0 8ZM5 11q4-1 7 2t8 0',
    mcal:'M5 5h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V7q0-2 2-2ZM3 10h18M8 3v4m8-4v4m-7 8 2 2 4-4',
    github:icons.code,repos:icons.folder,issues:'M21 12a9 9 0 1 0-18 0 9 9 0 0 0 18 0Zm-9-1a1 1 0 1 0 .01 0',
    prs:'M5 7v10m0 0a2 2 0 1 0 .01 0M5 3a2 2 0 1 0 .01 0M18 17a2 2 0 1 0 .01 0M18 17V9q0-4-4-4h-3m3-3-3 3 3 3',
    google:icons.search,maps:'M20 10q0 5-8 12Q4 15 4 10a8 8 0 1 1 16 0ZM12 7a3 3 0 1 0 .01 0',
    ruta:'M3 18a3 3 0 1 0 6 0 3 3 0 1 0-6 0ZM15 6a3 3 0 1 0 6 0 3 3 0 1 0-6 0ZM9 18h9a3 3 0 0 0 0-6H6a3 3 0 1 1 0-6h9'
  };
  for(const [key,path] of Object.entries(glyphs))icons['plugin-'+key]=path;
  const groups=[['google','Google Workspace'],['microsoft','Microsoft 365'],['github','GitHub'],['web','Búsqueda y mapas']];
  const settings={
    google:['https://console.cloud.google.com/auth/clients','Crea un cliente OAuth de aplicación web. Activa la API de cada servicio que quieras usar y registra esta URI de redirección.'],
    microsoft:['https://entra.microsoft.com/','Registra una aplicación para cuentas personales y de organización. Habilita los flujos de cliente público e introduce el ID de aplicación.'],
    github:['https://github.com/settings/developers','Registra una OAuth App y activa Device Flow. Solo necesitas su Client ID.']
  };
  function external(url,label){
    const a=el('a',label,'secondary');
    if(new URL(url).protocol!=='https:')throw Error('Enlace no disponible.');
    a.href=url;a.target='_blank';a.rel='noopener noreferrer';a.referrerPolicy='no-referrer';a.append(icon('external'));return a;
  }
  function open(request={}){
    const gen=generation,endpoint=P('/plugins'),pane=el('div');
    pane.id='pluginPane';sheet('Plugins',pane);
    const current=()=>gen===generation&&pane.isConnected&&$('sheet').open;
    const call=(op,service='',query='')=>api(endpoint,{op,service,query});
    const note=text=>el('p',text), label=text=>el('small',text);
    let services=[],serial=0,auth=false;
    const live=el('p',undefined,'pluginNote');
    live.setAttribute('role','status');
    function paint(title,...nodes){
      if(!current())return;
      serial++;live.textContent='';set('sheetTitle',title);pane.replaceChildren(...nodes,live);$('sheet').scrollTop=0;
    }
    async function run(work,message='Consultando…'){
      if(!current())return;
      const mark=++serial;live.textContent=message;
      pane.querySelectorAll('input,button').forEach(v=>v.disabled=true);
      try{
        const done=await work();
        if(current()&&mark===serial){live.textContent='';done()}
      }catch(e){if(current()&&mark===serial)live.textContent=e.message}
      finally{if(current()&&mark===serial)pane.querySelectorAll('input,button').forEach(v=>v.disabled=false)}
    }
    function home(){
      const intro=el('div',undefined,'pluginIntro');
      intro.append(label('Proyecto · '+id),label('Solo lectura'));
      const blocks=[intro];
      for(const [provider,title] of groups){
        const grid=el('div',undefined,'pluginGrid');
        grid.dataset.group=provider;
        for(const s of services.filter(v=>v.provider===provider)){
          const status=s.link?'Abrir enlace':s.connected?'Conectado':s.stored?'Reconectar':!s.requires?'Público':s.configured?'Conectar':'Configurar';
          const tile=btn('',()=>detail(s),'pluginTile');
          tile.dataset.plugin=s.key;
          const short={gcal:'Calendario',mcal:'Calendario',drive:'Drive',maps:'Maps',ruta:'Rutas',issues:'Issues'};
          tile.setAttribute('aria-label',s.title+' · '+status);
          tile.append(icon('plugin-'+s.key),el('strong',short[s.key]||s.title),el('small',status,s.connected?'linked':''));
          grid.append(tile);
        }
        blocks.push(el('h3',title),grid);
      }
      paint('Plugins',...blocks);
    }
    function back(action=home,text='Todos los plugins'){return btn('‹  '+text,action,'pluginBack')}
    function display(data,key,query='',execute=false){
      services=data.services;
      if(data.authorizing){
        const title=services.find(v=>v.key===data.authorizing)?.title||data.authorizing;
        paint('Conexión pendiente',note('Esperando autorización para '+title+'. Si ya terminaste, actualiza el estado.'),
          btn('Actualizar',()=>refresh(key,query),'primary'),
          btn('Cancelar solicitud',()=>run(async()=>{await call('cancel');return ()=>refresh()}),'secondary'));
        return;
      }
      const s=services.find(v=>v.key===key);
      if(s)detail(s,query,execute);else home();
    }
    function configure(s,q){
      const [url,info]=settings[s.provider],google=s.provider==='google';
      const x=el('input'),f=el('form',undefined,'pluginForm');
      const nodes=[back(()=>detail(s,q),s.title),note(info)];
      if(google){
        nodes.push(el('code','http://127.0.0.1:8976/oauth/google'));
        x.type='file';x.accept='.json,application/json';x.setAttribute('aria-label','Archivo JSON del cliente OAuth web');
      }else{
        x.placeholder='Client ID';x.setAttribute('aria-label',x.placeholder);
        x.autocomplete='off';x.autocapitalize='off';x.spellcheck=false;x.maxLength=80;
      }
      x.required=true;x.id='pluginClient';
      f.append(x,el('button','Guardar en este proyecto','primary'));
      f.onsubmit=e=>{
        e.preventDefault();
        run(async()=>{
          if(google&&x.files[0].size>32768)throw Error('El archivo supera 32 KiB.');
          const value=google?await x.files[0].text():x.value.trim();
          if(!current())return;
          const data=await call('setup',s.provider,value);
          return ()=>display(data,s.key,q);
        },'Guardando…');
      };
      paint('Configurar aplicación',...nodes,external(url,'Registro de aplicaciones'),f,note('Usa tu propia aplicación. Guarda el registro solo en dispositivos de confianza. Nunca pegues claves ni tokens en el chat.'));
    }
    function confirmChange(title,info,action,goBack,doIt){
      paint(title,note(info),btn(action,doIt,'danger'),btn('Volver',goBack,'secondary'));
    }
    function authorize(s,q){
      run(async()=>{
        const login=await call('connect',s.key);
        if(!current()){await call('cancel').catch(()=>{});return}
        auth=true;
        return ()=>{
          const stop=()=>{if(auth){auth=false;call('cancel').catch(()=>{})}};
          $('sheet').addEventListener('close',stop,{once:true});
          const nodes=[note(login.code?'Abre el sitio oficial y escribe este código temporal.':'Autoriza la cuenta desde el navegador de este dispositivo.')];
          if(login.code)nodes.push(el('code',login.code,'pluginCode'));
          const cancel=btn('Cancelar',()=>run(async()=>{
            await call('cancel');auth=false;return ()=>detail(s,q);
          },'Cancelando…'),'secondary');
          paint('Conectar '+s.title,...nodes,external(login.url,'Autorizar en el navegador'),note('Vuelve a esta ventana después de autorizar. Si la cierras, se cancelará la solicitud.'),cancel);
          const mark=serial;
          async function poll(){
            if(!auth||mark!==serial)return;
            if(!current()){stop();return}
            try{
              const status=await call('status');
              if(!current()||mark!==serial)return;
              if(!status.waiting){
                auth=false;
                $('sheet').removeEventListener('close',stop);
                if(status.ok_auth)return refresh(s.key,q);
                detail(s,q);live.textContent=status.message||'Conexión cancelada.';return;
              }
              live.textContent='Esperando tu autorización…';
            }catch(e){if(current()&&mark===serial)live.textContent=e.message}
            if(auth&&mark===serial)setTimeout(poll,2200);
          }
          poll();
        };
      },'Preparando la conexión…');
    }
    function study(s,q,data,file){
      const goBack=()=>detail(s,q,false,data);
      paint('Estudiar archivo',note(file.title),note('DEM descargará este archivo de Drive e indexará su texto en la biblioteca de '+id+'. Desconectar Drive conservará el libro.'),
        btn('Descargar y estudiar',()=>run(async()=>{
          const r=await call('study','drive',file.book);
          return ()=>paint('Biblioteca',note(r.message),btn('Abrir biblioteca',()=>{closeSheet();return openStudy()},'primary'),back(goBack,'Resultados'));
        },'Descargando e indexando…'),'primary'),btn('Cancelar',goBack,'secondary'));
    }
    function result(s,q,data){
      const list=el('div',undefined,'pluginList');
      list.setAttribute('aria-live','polite');
      if(!data.items.length)list.append(note('Sin resultados. Prueba otro filtro.'));
      for(const file of data.items){
        const card=el('article');
        card.append(el('strong',file.title));
        if(file.detail)card.append(note(file.detail));
        const actions=row();
        if(file.url)actions.append(external(file.url,s.link?'Abrir en '+(s.key==='ruta'?'Google Maps':s.title):'Abrir'));
        if(file.book)actions.append(btn('Estudiar',()=>study(s,q,data,file),'primary'));
        if(actions.childElementCount)card.append(actions);
        list.append(card);
      }
      return list;
    }
    function detail(s,q='',execute=false,data=null){
      const again=()=>detail(s,q),nodes=[back(),note(s.hint)];
      const ready=!s.requires||s.connected;
      const query=v=>run(async()=>{
        const items=await call('query',s.key,v);
        return ()=>detail(s,v,false,items);
      });
      if(ready){
        const f=el('form',undefined,'pluginForm'),x=el('input');
        const fixed=['repos','mcal'].includes(s.key);
        if(!fixed){
          x.id='pluginQuery';x.value=q;x.type='search';x.maxLength=600;x.autocomplete='off';x.autocapitalize='off';x.spellcheck=false;
          x.required=s.link||['github','issues','prs'].includes(s.key);
          x.placeholder=x.required?s.key==='ruta'?'San Juan | Ponce':s.hint:'Filtro opcional';
          x.setAttribute('aria-label',s.hint);f.append(x);
        }
        f.append(el('button',s.link?'Preparar enlace':fixed?'Consultar':'Buscar','primary'));
        f.onsubmit=e=>{e.preventDefault();query(x.value.trim())};nodes.push(f);
        if(data)nodes.push(result(s,q,data));
      }else if(q)nodes.push(el('code',q));
      if(!s.link){
        const account=s.provider==='github'?'GitHub':s.title;
        if(s.connected||s.stored){
          nodes.push(label((s.connected?'Conexión activa · ':'Revisa el acceso · ')+account),btn('Desconectar',()=>confirmChange('Desconectar '+account,'Se eliminará el acceso local de este proyecto. Puedes retirar también el permiso en tu cuenta.','Desconectar',again,()=>run(async()=>{
            const r=await call('disconnect',s.key);return ()=>display(r,s.key,q);
          })),'secondary'));
        }
        if(!s.connected&&s.configured){
          nodes.push(btn('Conectar '+account,()=>authorize(s,q),ready?'secondary':'primary'));
          if(!services.some(v=>v.provider===s.provider&&(v.stored||v.connected)))nodes.push(btn('Retirar registro de aplicación',()=>confirmChange('Retirar registro','Para volver a conectar servicios de este proveedor tendrás que configurarlo de nuevo.','Retirar',again,()=>run(async()=>{
            const r=await call('forget',s.provider);return ()=>display(r,s.key,q);
          })),'pluginBack'));
        }else if(!s.connected)nodes.push(btn('Configurar '+(s.provider==='google'?'Google':s.provider==='microsoft'?'Microsoft':'GitHub'),()=>configure(s,q),ready?'secondary':'primary'));
      }
      nodes.push(label(':'+s.key+'  ·  '+(s.link?'El enlace se abre fuera de DEM':'Consulta directa sin modelo de IA')));
      paint(s.title,...nodes);
      if(ready&&execute&&(!s.link||q)&&(!['github','issues','prs'].includes(s.key)||q))query(q);
    }
    function refresh(key,q,execute=false){
      return run(async()=>{
        const data=await call('list');
        return ()=>display(data,key,q,execute);
      },'Cargando servicios…');
    }
    paint('Plugins',btn('Reintentar',()=>refresh(),'secondary'));
    return refresh(request.service,request.query,request.op==='query');
  }
  return {open};
})();


// Live Mode. Un turno de voz usa el mismo proyecto y circuito de revisión del chat.
function liveConversation(host) {
  let turn=null, input=null, output=null, timer=null;
  function clear(){clearTimeout(timer);timer=null}
  function stop(reason=''){
    if(!turn)return;
    turn=null;
    clear();
    const rec=input;
    input=null;
    if(rec){try{rec.abort()}catch{}}
    if(output){output=null;host.synth.cancel()}
    host.display('');
    if(reason)host.notice(reason);
  }
  function current(session){
    if(turn!==session)return false;
    if(!host.visible()||session.project!==host.project()){stop();return false}
    return true;
  }
  function later(fn,ms){clear();timer=setTimeout(fn,ms)}
  function listen(session){
    if(!current(session))return;
    if(!host.ready()){stop('Live Mode en pausa. Revisa el chat.');return}
    session.phase='listen';
    session.run=null;
    session.previous=host.last()?.id;
    host.display('Escuchando…');
    let text='';
    try{
      const rec=input=new host.Recognition();
      rec.lang=host.lang;
      rec.continuous=false;
      rec.interimResults=false;
      rec.maxAlternatives=1;
      rec.onresult=e=>{
        if(input!==rec||!current(session)||text)return;
        const words=Array.from(e.results).filter(part=>part.isFinal).map(part=>part[0].transcript.trim());
        text=words.join(' ').trim();
        if(text){
          host.display('Procesando…');
          later(()=>stop('El micrófono no se cerró a tiempo. Inténtalo de nuevo.'),4000);
          try{rec.stop()}catch{}
        }
      };
      rec.onerror=e=>{
        if(input!==rec||!current(session))return;
        const errors={'not-allowed':'Autoriza el micrófono de este sitio para conversar.',
          'service-not-allowed':'El navegador bloqueó el reconocimiento de voz.',
          'audio-capture':'El micrófono no está disponible.',
          'no-speech':'No escuché nada. Toca Live Mode para volver a hablar.',
          'network':'El servicio de voz perdió la conexión.'};
        stop(errors[e.error]||'Se interrumpió el reconocimiento de voz.');
      };
      rec.onend=()=>{
        if(input!==rec||!current(session))return;
        input=null;
        clear();
        if(!text){stop('No recibí voz. Puedes tocar Live Mode para volver a hablar.');return}
        if(/^(?:det[eé]n|termina|para|sal de|apaga|cierra) (?:el )?(?:modo (?:de )?voz|live mode|modo en vivo)[.?!]*$/i.test(text)){
          stop('Live Mode apagado.');return;
        }
        if(text.startsWith(':')||text.length>16000){
          stop('Usa el teclado para los comandos y los mensajes largos.');return;
        }
        if(!host.ready()||session.previous!==host.last()?.id){
          stop('Cambió la conversación. No envié el dictado.');return;
        }
        session.text=text;
        session.phase='send';
        host.display('Esperando a DEM…');
        later(()=>stop('Consulta el chat para ver el resultado.'),120000);
        host.submit(text,()=>current(session)).then(sent=>{
          if(!current(session))return;
          if(!sent){stop();return}
          session.phase='wait';
          update();
        }).catch(err=>{if(current(session))stop(err.message||'No pude enviar la voz.')});
      };
      later(()=>stop('Live Mode se apagó por inactividad.'),45000);
      rec.start();
    }catch{stop('El navegador no pudo iniciar el reconocimiento de voz.')}
  }
  function speak(session,text){
    session.phase='speak';
    host.display('Hablando…');
    try{
      const utterance=output=new host.Utterance(text);
      utterance.lang=host.lang;
      utterance.onend=()=>{
        if(output!==utterance||!current(session))return;
        output=null;
        later(()=>listen(session),350);
      };
      utterance.onerror=()=>{
        if(output===utterance&&current(session))stop('La respuesta está en el chat. Revisa la voz del dispositivo.');
      };
      later(()=>stop('Live Mode pausado. La respuesta sigue en el chat.'),120000);
      host.synth.speak(utterance);
    }catch{stop('No pude reproducir la respuesta. Puedes leerla en el chat.')}
  }
  function update(){
    const s=turn;
    if(!s||!current(s))return;
    const r=host.last();
    if(s.phase==='listen'&&(!host.ready()||r?.id!==s.previous)){stop();return}
    if(s.phase!=='wait'||!r||r.id===s.previous)return;
    if(r.client!==host.client()||r.prompt!==s.text||(s.run&&s.run!==r.id)){
      stop('La conversación cambió. Live Mode quedó apagado.');return;
    }
    s.run=r.id;
    if(['running','planning','verifying'].includes(r.status))return;
    if(r.status==='pending'){stop('Hay una propuesta para revisar en pantalla.');return}
    if(!['done','waiting'].includes(r.status)){stop('Live Mode en pausa. Revisa el último mensaje.');return}
    const text=(r.reply||'').replace(/```[\s\S]*?(?:```|$)/g,' Código en pantalla. ')
      .replace(/https?:\/\/\S+/g,'enlace en pantalla').replace(/[\*_`#]+/g,'').replace(/\s+/g,' ').trim();
    if(!text){stop();return}
    speak(s,text.length>900?text.slice(0,860)+'… Puedes leer el resto en pantalla.':text);
  }
  function toggle(){
    if(turn){stop();return}
    if(!host.ready()||!host.visible()){host.notice('Termina la tarea o el borrador antes de hablar.');return}
    if(!host.Recognition||!host.synth||!host.Utterance){
      host.notice('Este navegador no admite conversación continua por voz. Puedes dictar en Android.');
      host.nativeFallback?.();return;
    }
    turn={project:host.project()};
    listen(turn);
  }
  return {toggle,update,stop};
}

if(!demo&&$('send')){
  const button=btn('',()=>voice.toggle()), state=el('small');
  button.id='liveVoice';
  state.id='liveVoiceState';
  state.setAttribute('role','status');
  state.hidden=true;
  button.title='Live Mode · El reconocimiento del navegador puede procesar audio en línea';
  button.style.cssText='padding:0 8px;flex:none;border:1px solid var(--line);border-radius:22px;gap:5px';
  state.style.cssText='color:var(--green);padding:2px 6px';
  const mode=$('mode').parentElement;
  mode.style.overflow='hidden';
  $('mode').style.cssText='max-width:100%;text-overflow:ellipsis';
  $('send').before(button);
  $('prompt').before(state);
  function display(status){
    state.textContent=status?'Live Mode · '+status:'';
    state.hidden=!status;
    button.setAttribute('aria-pressed',String(!!status));
    button.setAttribute('aria-label',status?'Detener Live Mode':'Iniciar Live Mode');
    button.style.color=status?'var(--green)':'var(--accent)';
    button.replaceChildren(icon(status?'stop':'voice'));
  }
  display('');
  const voice=window.DemVoice=liveConversation({
    Recognition:window.SpeechRecognition||window.webkitSpeechRecognition,
    Utterance:window.SpeechSynthesisUtterance,synth:window.speechSynthesis,
    lang:navigator.languages?.find(l=>/^es(-|$)/i.test(l))||'es-PR',
    project:()=>id, client:()=>window.DEM?.client, last:()=>runs.at(-1),
    visible:()=>!document.hidden&&page==='presence'&&$('pair').hidden&&!$('sheet').open,
    ready:()=>!!sessionKey&&!!window.DEM?.client&&!active&&!pending&&!connecting&&!sending&&
      !attachment&&!$('prompt').value.trim(),
    submit,display,notice:toast,nativeFallback:()=>window.DemAndroid?.open('dictate')
  });
  window.addEventListener('pagehide',()=>voice.stop());
  document.addEventListener('visibilitychange',()=>{if(document.hidden)voice.stop()});
  $('prompt').addEventListener('input',()=>voice.stop());
  $('send').addEventListener('click',()=>voice.stop(),true);
  document.addEventListener('dem:view',()=>voice.update());
  document.addEventListener('keydown',e=>{if(e.key==='Escape')voice.stop()});
  new MutationObserver(()=>{if(document.querySelector('dialog[open]'))voice.stop()})
    .observe(document.body,{attributes:true,attributeFilter:['open'],subtree:true});
}

/* DEM Workspace: local project documents. */
if(!demo && $('study')){
  const launch=btn('Documentos del proyecto',()=>openWorkspace(),'secondary');
  launch.id='workspaceOpen';
  $('study').before(launch);
  async function openWorkspace(){
    const project=id, base='/api/projects/'+encodeURIComponent(project)+'/workspace';
    const list=el('div'), status=el('p'), title=el('input'), body=el('textarea');
    title.placeholder='Título'; title.maxLength=200; title.setAttribute('aria-label','Título');
    body.placeholder='Escribe tu documento…'; body.rows=12; body.setAttribute('aria-label','Contenido');
    body.style.cssText='width:100%;min-height:220px;resize:vertical';
    title.style.width='100%';
    status.setAttribute('role','status');
    let selected=null, baseline=['',''], after=0, busy=false;
    const current=()=>id===project && $('sheet').open && list.isConnected;
    const changed=()=>title.value!==baseline[0]||body.value!==baseline[1];
    function fill(p){
      selected=p; title.value=p?.title||''; body.value=p?.body||'';
      baseline=[title.value,body.value]; status.textContent=p?'Revisión '+p.revision:'Documento nuevo';
    }
    async function perform(fn){
      if(busy||!current())return;
      busy=true; save.disabled=true; title.disabled=true; body.disabled=true;
      try{await fn()}catch(e){if(current())status.textContent=e.message}
      finally{busy=false;save.disabled=false;title.disabled=false;body.disabled=false}
    }
    async function load(reset){
      if(reset){after=0;list.replaceChildren()}
      const data=await api(base+'?after='+after);
      if(!current())return;
      for(const [key,name,rev] of data.pages){
        list.append(btn(name+' · v'+rev,()=>perform(async()=>{
          if(changed()&&!confirm('¿Descartar los cambios sin guardar?'))return;
          const result=await api(base+'/'+key);
          if(current())fill(result.page);
        }),'secondary'));
        after=key;
      }
      more.hidden=data.pages.length<50;
    }
    const save=btn('Guardar',()=>perform(async()=>{
      const payload={title:title.value,body:body.value};
      if(selected){payload.id=selected.id;payload.revision=selected.revision}
      const result=await api(base,payload);
      if(current()){fill(result.page);status.textContent='Guardado · revisión '+result.page.revision;await load(true)}
    }),'primary');
    const query=el('input'); query.type='search'; query.placeholder='Buscar en documentos'; query.setAttribute('aria-label','Buscar documentos');
    const searchButton=btn('Buscar',()=>perform(async()=>{
      const result=await api(base+'?q='+encodeURIComponent(query.value));
      if(!current())return;
      list.replaceChildren(); more.hidden=true;
      for(const hit of result.matches){
        const item=el('div');
        item.append(btn(hit.title+' · v'+hit.revision,()=>perform(async()=>{
          if(changed()&&!confirm('¿Descartar los cambios sin guardar?'))return;
          const result=await api(base+'/'+hit.id);
          if(current())fill(result.page);
        }),'secondary'),el('p',hit.excerpt));
        list.append(item);
      }
      if(!result.matches.length)list.append(el('p','Sin coincidencias'));
    }));
    const all=btn('Ver todas',()=>perform(()=>load(true)));
    const more=btn('Más páginas',()=>perform(()=>load(false)));
    const fresh=btn('Nueva página',()=>{if(!busy&&current()&&(!changed()||confirm('¿Descartar los cambios sin guardar?')))fill(null)},'secondary');
    list.style.cssText='display:flex;flex-direction:column;gap:6px;max-height:180px;overflow:auto';
    const privacy=el('input'); privacy.type='checkbox'; privacy.disabled=true;
    const label=el('label'); label.append(privacy,document.createTextNode(' Compartir fragmentos relevantes con el modelo de IA en este proyecto'));
    const privacyStatus=el('small','Desactivado por defecto. El modelo puede ser remoto.');
    const settingsPath='/api/projects/'+encodeURIComponent(project)+'/workspace-context';
    privacy.onchange=async()=>{
      const requested=privacy.checked; privacy.disabled=true;
      try{const result=await api(settingsPath,{enabled:requested});privacy.checked=result.enabled}
      catch(e){privacy.checked=!requested;privacyStatus.textContent=e.message}
      finally{privacy.disabled=false}
    };
    sheet('Documentos · '+project,fresh,row(query,searchButton),all,list,more,title,body,save,status,label,privacyStatus);
    api(settingsPath).then(result=>{if(current()){privacy.checked=result.enabled;privacy.disabled=false}}).catch(e=>{if(current())privacyStatus.textContent=e.message});
    fill(null); await perform(()=>load(true));
  }
}
