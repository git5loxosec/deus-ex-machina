'use strict';
const $=id=>document.getElementById(id);
const icons={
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
let active=false,pending=false,sending=false,generation=0,pollId,signature='',inspect=false,loadedFiles=[],versions=[],currentFile='',currentVersion='',revision='',saved='',dirty=false;
const P=path=>'/api/projects/'+id+path;
async function api(path,body,method,signal){
  if(demo)throw Error('Esta es una vista previa del diseño.');
  let response;
  try{
    response=await fetch(path,{method:method||(body===undefined?'GET':'POST'),headers:{'Authorization':['Bearer',sessionKey].join(' '),'Content-Type':'application/json'},body:body===undefined?undefined:JSON.stringify(body),cache:'no-store',redirect:'error',signal});
  }catch{throw Error('Sin conexión. Revisa que DEM siga abierto en Termux.')}
  if(response.status===423){location.replace('/');throw Error('Sesión suspendida.')}
  if(response.status===401){show('pair');set('reason','La sesión cambió. Usa el nuevo enlace de Termux.');clearTimeout(pollId);throw Error('Conecta la sesión actual.')}
  let data;
  try{data=await response.json()}catch{throw Error('Revisa los datos enviados · HTTP '+response.status)}
  if(!response.ok||data.ok===false)throw Error(data.error||'No se pudo completar');
  return data;
}
function sheet(title,...children){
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
  if(page!==dest){show('toast',false)}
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
  window.Lab?.hide();
  currentFile=currentVersion=revision=saved='';dirty=false;loadedFiles=[];versions=[];show('editor',false);show('codeEmpty');$('source').value='';$('fileList').replaceChildren();
}
function canDiscard(){return !dirty||confirm('¿Descartar los cambios sin guardar de '+currentFile+'?')}
async function switchTo(target,submitted=false,restore=true){
  if(!canDiscard())return;
  window.DemAndroid?.release();
  window.DemProgress?.leave(id,submitted);
  closeSheet();cancelState();generation++;
  id=target;keep('dem.project',id);
  runs=[];pins=[];DemHistory.reset();signature='';taskCursor='';active=false;pending=false;
  $('history').replaceChildren();$('console').replaceChildren();$('matches').replaceChildren();
  resetJournal();$('term').value=$('pin').value=$('prompt').value=$('command').value='';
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
async function settings(){
  const data=await api('/api/info');
  const opts=[el('p',DemRelease.label(data.version)+' · '+Math.floor(data.uptime/60)+' min · '+(data.rss_kb?(data.rss_kb/1024).toFixed(1)+' MiB':'RAM sin datos')+' · '+data.tasks+' tareas activas'),
    item('voice','Misiones','Retomar objetivos y automatizar cambios de pantalla',Missions.open),
    item('code','Código y versiones','Probar cambios de Studio y del núcleo',()=>{closeSheet();DEM.panel('source')}),
    item('spark','Modelos',data.providers.join(' / ')||'Configurar proveedor',modelSetup),
    item('folder',proj.name,'Nombre, descripción, etiquetas y publicación',projectOptions),
    item('studio','Personalizar Studio','Editar HTML, estilos y comportamiento',()=>switchTo('dem-studio')),
    item('code','Código de DEM','Abrir una copia editable del núcleo Rust',async()=>{if(!canDiscard())return;const x=await api('/api/source',{});dirty=false;await switchTo(x.project.id);await go('code');if(x.notice)toast(x.notice)}),
    item('lock','Proteger sesión','Pausar tareas y revocar el acceso de las pestañas',()=>confirmAction('Proteger sesión','Se detendrán las tareas administradas por DEM. Los proyectos se conservan. La recuperación se hace desde Termux.',async()=>{try{await api('/api/defense/pause',{})}finally{location.replace('/')}},'Pausar y proteger')),
    item('terminal','Guía de uso','Comandos, permisos y accesos rápidos',help)];
  if(id==='dem-core')opts.push(el('p','Para usar los cambios del núcleo, revisa la copia, ejecuta cargo test y después bash install.sh --build en el directorio del proyecto. Reinicia DEM.'));
  if(id==='dem-studio')opts.push(el('p','En Código pulsa Activar para revisar las diferencias. Usa :reset-ui para volver a la interfaz integrada.'));
  sheet('Ajustes',...opts);
}
$('settings').onclick=settings;
function help(){
  sheet('Atajos y permisos',
    el('p','Alt + 1…5 cambia de vista. Ctrl o ⌘ + S guarda el archivo. Ctrl o ⌘ + Enter envía el mensaje. En pantallas táctiles, Enter añade una línea.'),
    el('p','Pide el comportamiento y la ubicación. Prueba «Crea un botón “Pulso” antes de Enviar que cuente los toques».'),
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
$('plus').onclick=()=>sheet('Acciones rápidas',
  item('pick','Señalar en DEM','Indica a DEM dónde quieres el cambio',()=>{closeSheet();DEM.pick()}),
  item('voice','Android y archivos','Energía, dictado, avisos y entregables',()=>DemAndroid.open()),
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
  const last=runs.at(-1);
  active=working(last);pending=last?.status==='pending';
  document.body.classList.toggle('reviewing',pending);
  $('send').disabled=sending;
  $('send').replaceChildren(icon(active?'stop':pending?'check':'up'));
  $('send').setAttribute('aria-label',active?'Detener tarea':pending?'Revisar plan':'Enviar tarea');
  $('command').disabled=sending||active||pending;
  show('taskBadge',(active||pending)&&page!=='presence');
  set('seeTask',pending?'Revisar plan':states[last?.status]||'');
  $('saveFile').disabled=!dirty||!!currentVersion||active||pending;
}
$('seeTask').onclick=()=>go('presence');
function review(r,node){
  const panel=el('div',undefined,'review');
  panel.append(el('p','Revisa los pasos pendientes. Tu aprobación se aplica una sola vez y caduca a los 30 minutos.'));
  const share=el('input');share.type='checkbox';
  if(r.rounds>0&&['run_shell','core_check'].includes(r.steps.at(-1)?.tool)){
    const label=el('label');label.append(share,' Compartir esta salida con el modelo para continuar');panel.append(label);
  }
  async function decide(yes,lab=false,consent=false,activate=false){
    if(sending)return;
    sending=true;controls();
    try{await api(P('/decision'),{ticket:r.ticket,yes,lab,activate,share:lab?consent:share.checked,client:window.DEM?.client});await sync(true)}
    finally{sending=false;controls()}
  }
  if(r.steps.at(-1)?.tool==='run_shell')panel.append(el('code','$ '+r.steps.at(-1).label));
  if(info.local_approval&&['run_shell','core_check','cd'].includes(r.steps.at(-1)?.tool)){
    panel.append(el('strong','Revisión en Termux'),el('p','Esta interfaz usa código personalizado. Revisa la propuesta en la terminal de DEM. La decisión se reflejará aquí.'),el('pre',':use '+id+'\n:pending\n:approve '+r.ticket),btn('Descartar',()=>decide(false),'secondary'));
    node.append(panel);return
  }
  panel.append(row(btn('Descartar',()=>decide(false),'secondary'),btn(r.lab?'Guardar versión':'Aprobar',()=>decide(true),'primary')));
  window.Lab?.offer(panel,r,decide);
  node.append(panel);
}
function renderRun(r,resolved){
  const block=el('article',undefined,'run');
  block.dataset.task=r.id;
  const head=el('div',undefined,'identity');
  head.append(icon('voice'),document.createTextNode('DEM'),el('span',r.status==='waiting'&&resolved?'Respondida':r.status==='done'&&r.evidence?r.evidence:states[r.status],working(r)?'working':''));
  block.append(el('div',r.prompt,'question'),head);
  if(r.goal)block.append(el('div',r.goal,'goal'));
  window.DemPlan?.render(r,block);
  window.Missions?.criteria(r,block);
  if(r.lab)window.Lab?.progress(r,block);
  for(const s of r.steps){
    const detail=el('details'),sum=el('summary');
    sum.append(el('b',labels[s.tool]||s.tool),document.createTextNode(s.label));
    detail.open=s.state==='pending'||(s.state==='running'&&s.tool==='core_check')||(s.state==='failed'&&r.status!=='pending')||r.rounds===0;
    detail.append(sum,el('pre',s.output||states[s.state]));block.append(detail);
  }
  if(r.reply){
    const answer=el('div',undefined,'answer '+r.status);
    r.reply.split('```').forEach((s,i)=>answer.append(i%2?el('pre',s):document.createTextNode(s)));
    block.append(answer);
  }
  if(r.portrait && r.status==='done')DemPortrait.mount(block,r.portrait);
  if(r.status==='pending')review(r,block);
  if(!working(r)){
    const foot=el('div',undefined,'receipt');
    foot.append(el('span',[r.provider||'Local',r.rounds?r.rounds+' rondas':'',r.elapsed_ms+' ms',new Date(r.created*1000).toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'})].filter(Boolean).join(' · ')));
    if(r.status==='done'&&(r.goal==='Personalizar DEM'||r.ui_focus==='palette'||r.steps.some(s=>s.tool==='ui_apply'))){
      foot.append(btn('Ver inicio',()=>{$('brand').click()}),btn('Deshacer',()=>submit(':ui deshacer')));
    }
    if(r.version&&r.lab?.phase==='activated')foot.append(btn('Ver código',async()=>{await go('code');if(!dirty&&r.steps[r.pending_at])await openFile(r.steps[r.pending_at].label)}),btn('Revertir',()=>DEM.review(null)));
    else if(r.version)foot.append(id==='dem-studio'?btn('Activar v'+r.version,()=>DEM.review(r.version)):btn('Ver v'+r.version,()=>go(id==='dem-core'?'code':'preview')));
    if(id==='dem-core'&&r===runs.at(-1)&&r.status==='done'&&window.Lab){
      if(r.package&&!r.package.backup)foot.append(btn('Revisar instalación',()=>Lab.install(r),'installButton'));
      else if(r.lab?.phase==='saved')foot.append(btn('Preparar actualización',()=>submit(':core release')));
    }
    if(r.goal==='Plan del proyecto'||r.task_id)foot.append(btn('Ver plan',()=>Agenda.board()));
    if(r.reply)foot.append(btn('Copiar',async()=>{await navigator.clipboard.writeText(r.reply);toast('Copiado')}));
    if(r===runs.at(-1)&&['interrupted','expired','failed','stopped'].includes(r.status)&&!r.prompt.startsWith(':'))foot.append(btn('Retomar',()=>submit(':continue '+r.id)));
    block.append(foot);
    window.DemProgress?.attach(r,block);
  }
  return block;
}
function paint(keepScroll=false){
  const chat=$('stream'),prevHeight=chat.scrollHeight;
  show('welcome',runs.length===0);show('timeline',runs.length>0);show('resumeChat',false);window.DEM?.report();
  DemHistory.paint(runs,renderRun);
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
    return row(el('span',p.text),remove);
  }));
}
let refreshCount=0,taskCursor='';
const stateRequests=new Set();
function cancelState(){
  clearTimeout(pollId);refreshCount++;
  for(const request of stateRequests)request.abort();
  stateRequests.clear();
}
window.addEventListener('pagehide',cancelState);
window.addEventListener('pageshow',e=>{if(e.persisted&&!document.hidden)sync(true).catch(e=>toast(e.message))});
async function sync(force=false){
  if(demo||!sessionKey)return;
  const g=generation,n=++refreshCount,request=new AbortController();
  stateRequests.add(request);
  clearTimeout(pollId);
  try{
    const data=await api(P('/state')+(!force&&taskCursor?'?cursor='+encodeURIComponent(taskCursor):''),undefined,'GET',request.signal);
    if(g!==generation||n!==refreshCount)return;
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
  }catch(e){
    if(!request.signal.aborted&&g===generation&&n===refreshCount)throw e;
  }finally{
    stateRequests.delete(request);
    if(g===generation&&n===refreshCount&&!document.hidden&&$('pair').hidden)
      pollId=setTimeout(()=>sync().catch(e=>toast(e.message)),active?650:pending?3500:14000);
  }
}
$('older').onclick=()=>DemHistory.older().catch(e=>toast(e.message));
document.addEventListener('visibilitychange',()=>{if(document.hidden)cancelState();else if($('pair').hidden)sync().catch(e=>toast(e.message))});
function grow(){const x=$('prompt');x.style.height='auto';x.style.height=Math.max(45,x.scrollHeight)+'px'}
$('prompt').oninput=grow;
async function submit(text){
  if(!text.trim()||sending)return;
  let routed=false;
  const sendingText=$('prompt').value,originalAttachment=attachment;
  const typed=text.trim()===sendingText.trim()||!!originalAttachment&&text.startsWith(sendingText.trim()+'\nReferencia de diseño');
  function clearSent(){
    if(typed&&($('prompt').value===sendingText&&attachment===originalAttachment||routed&&$('prompt').value===text)){
      $('prompt').value='';grow();resetSelection();
    }
  }
  const native={':android':'status',':bateria':'battery',':batería':'battery',':dictar':'dictate',':leer-agenda':'summary',':fondo-telefono':'wallpaper',':importar':'import',':exportar':'export'};
  if(text.trim().startsWith(':android ')){clearSent();return DemAndroid.open('settings')}
  if(Object.hasOwn(native,text.trim())){clearSent();return DemAndroid.open(native[text.trim()])}
  if(text.trim()===':agenda')return Agenda.navigate({kind:'projects'});
  if(text.trim()===':tareas'){await Agenda.board();$('prompt').value='';grow();return}
  if(active||pending){go('presence');toast('Resuelve primero la tarea actual.');return}
  if(!text.startsWith(':')||/^:(css|js|html|editar|quitar|modulo|mover|comando|eliminar-comando|ejecutar)\s/.test(text)){
    const gen=generation;
    let action;
    sending=true;controls();
    try{action=await api(P('/intent'),{query:text})}finally{sending=false;controls()}
    if(gen!==generation)return;
    if(typed&&($('prompt').value!==sendingText||attachment!==originalAttachment)){
      toast('Tu mensaje cambió. Revisa el borrador antes de enviarlo.');return;
    }
    if(['projects','newProject','openProject'].includes(action.kind)){
      if(attachment){toast('Quita la selección antes de cambiar de proyecto.');return}
      return Agenda.navigate(action);
    }
    if(action.kind==='android'){clearSent();return DemAndroid.open(action.op)}
    if(action.task)text=action.task;
    if(action.kind==='photo'){$('prompt').value='';grow();resetSelection();Universe.choose();return}
    if(['model','studio','core'].includes(action.kind)&&!info.providers.length){modelSetup();return}
    if(action.target==='dem-studio'&&info.studio_legacy&&['studio','snippet'].includes(action.kind)){
      DEM.panel('source');set('liveNotice','Tu borrador es de una versión anterior. Actualiza la base para usar el laboratorio. Conservaré tu mensaje.');return;
    }
    if(action.target!==id){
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
  if(text.startsWith(':remember ')){await api(P('/memory'),{op:'pin',text:text.slice(10)});$('prompt').value='';await sync(true);go('memory');return}
  if(text.startsWith(':improve ')||text.startsWith(':studio ')){
    const goal=text.slice(text.indexOf(' ')+1).trim();if(!goal||!canDiscard())return;
    if(text.startsWith(':improve ')&&!info.providers.length){modelSetup();return}
    const destination=text.startsWith(':improve ')?(await api('/api/source',{})).project.id:'dem-studio';
    if(id!==destination){dirty=false;await switchTo(destination,true,false)}
    $('prompt').value=goal;await submit(goal);return
  }
  if(text===':proteger'){await settings();Array.from($('sheetBody').querySelectorAll('.item')).find(x=>x.textContent.includes('Proteger sesión'))?.click();return}
  if(text===':misiones'){await Missions.open();return}
  if(text===':memory'){go('memory');return}
  if(text===':source'){const x=await api('/api/source',{});await switchTo(x.project.id);await go('code');if(x.notice)toast(x.notice);return}
  if(text===':studio'){await switchTo('dem-studio');return}
  if(text===':help'){help();return}
  const g=generation;
  sending=true;controls();
  try{
    await go('presence');await window.DEM?.feedback();
    if(g!==generation)return;
    await api(P('/chat'),{query:text.trim(),client:window.DEM?.client});
    if(g!==generation)return;
    clearSent();$('command').value='';
    await sync(true);
  }finally{sending=false;controls()}
}
$('send').onclick=async()=>{
  if(active){await api(P('/stop'),{});await sync(true);return}
  if(pending){down();return}
  const text=$('prompt').value.trim();
  if(!text){$('prompt').focus();return}
  await submit(text+(attachment?'\nReferencia de diseño o archivo (datos): '+attachment:''));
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
  e.preventDefault();await api(P('/memory'),{op:'pin',text:$('pin').value});$('pin').value='';await sync(true);
};
$('erase').onclick=()=>confirmAction('Vaciar memoria','Se borrarán las tareas, recordatorios, rutinas, notas, conversaciones, resultados y el directorio guardado de este proyecto. Se conservan archivos, versiones y copias manuales de la memoria.',async()=>{
  await api(P('/memory'),{op:'clear',confirm:'CONFIRMAR'});window.DemProgress?.forget(id);resetJournal();$('term').value='';$('matches').replaceChildren();await sync(true);
},'Vaciar');
$('findForm').onsubmit=async e=>{
  e.preventDefault();const g=generation,d=await api(P('/search')+'?q='+encodeURIComponent($('term').value));
  if(g===generation)$('matches').replaceChildren(...(d.matches.length?d.matches.map(x=>{const node=el('div');node.append(el('p',x[1]),threadPanel(x[0]));return node}):[el('p','Sin coincidencias. Usa tres letras o más.')]));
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

let openSerial=0;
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
  if(!dirty||currentVersion||!path)return;
  $('saveFile').disabled=true;field.readOnly=true;
  try{
    const result=await api(P('/file'),{path,content:data,revision});
    if(g!==generation||path!==currentFile)return;
    dirty=false;await listFiles(true);toast('Guardado · v'+result.version);
  }finally{field.readOnly=!!currentVersion;controls()}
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
  try{
    const data=await api('/api/info');
    previewKey=data.preview;window.demSafe=!!data.safe_ui;keep('dem.link',sessionKey);
    const list=await api('/api/projects');
    if(!list.projects.some(p=>p.id===id))id='principal';
    keep('dem.project',id);show('pair',false);await sync(true);await window.DEM?.start();window.Missions?.entered();
  }catch(e){show('pair');set('reason',e.message)}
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
