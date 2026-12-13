'use strict';
// Solo se solicitan los detalles del proyecto activo. Al cambiar de proyecto se invalidan las respuestas antiguas.
window.Agenda=(()=>{
  const notice=$('agendaNotice');
  const status={pendiente:'Pendiente',aprobacion:'Por aprobar',revision:'En revisión',bloqueada:'Bloqueada',hecha:'Hecha'};
  const date=new Intl.DateTimeFormat('es',{dateStyle:'medium',timeStyle:'short'});
  const compare=(a,b)=>b.attention-a.attention||(b.id===id)-(a.id===id)||a.name.localeCompare(b.name);
  let last=0,serial=0,deadline;
  function badge(rows){
    const count=rows.reduce((s,p)=>s+p.attention,0);
    const first=rows.find(p=>p.attention);
    notice.hidden=!count;
    const label=first?[count===1?'1 aviso':count+' avisos',first.name,first.alert].join(' · '):'';
    if(label!==notice.textContent)notice.textContent=label;
    notice.title=label;
    $('switch').classList.toggle('agendaAlert',!!count);
    $('switch').title=label||'Proyectos';
  }
  async function load(details=false){
    const turn=generation,seq=++serial;
    const {projects,refresh_in}=await api('/api/agenda?current='+encodeURIComponent(details?id:""));
    if(turn!==generation)return;
    projects.sort(compare);
    if(seq===serial){
      badge(projects);last=Date.now();
      clearTimeout(deadline);
      if(refresh_in>0&&refresh_in<=90){
        deadline=setTimeout(()=>refresh(true),refresh_in*1000+100);
      }
    }
    return projects;
  }
  function refresh(force=false){
    if(demo||document.hidden||!sessionKey||(!force&&Date.now()-last<45000))return;
    last=Date.now();
    load().catch(()=>{last=0});
  }
  const count=p=>p.total?p.done+' de '+p.total+' completadas':'Sin tareas en el plan';
  const action=(label,query,cls='secondary')=>btn(label,()=>run(query),cls);
  async function run(query){
    if(active||pending){closeSheet();await go('presence');toast('Revisa la tarea en curso.');return}
    if($('prompt').value.trim()||attachment){toast('Conservé tu borrador. Envíalo o déjalo vacío antes de continuar.');return}
    closeSheet();
    await submit(query);
  }
  function compose(text){
    if($('prompt').value.trim()||attachment){toast('Hay un borrador en el chat.');return}
    closeSheet();fillPrompt(text);
  }
  async function openProjects(){
    const rows=await load();if(!rows)return;
    const current=rows.find(p=>p.id===id);
    const input=form('Nombre','Nuevo proyecto','Crear',name=>navigate({kind:'newProject',name},false));
    const views=rows.map(p=>{
      const alerts=[p.due?(p.due===1?'1 vencida':p.due+' vencidas'):'',p.blocked?(p.blocked===1?'1 bloqueada':p.blocked+' bloqueadas'):''].filter(Boolean);
      const focus=p.alert||p.next?.title||p.focus||p.description;
      const line=[p.id,p.device?'DOT '+p.device:'',p.total?count(p):'',...alerts,focus].filter(Boolean).join(' · ');
      const entry=item(p.id===id?'check':p.id==='dem-studio'?'studio':'folder',p.name,line,async()=>{
        if(p.id!==id)await switchTo(p.id);
        if(p.id===id)await board();
      });
      entry.classList.add('agendaProject');
      if(p.attention)entry.classList.add('hasAlert');
      return entry;
    });
    const plan=btn('Ver plan · '+(current?.name||id),board,'secondary agendaCurrent');
    sheet('Proyectos',input,plan,...views);
  }
  async function navigate(action,fromPrompt=true){
    const epoch=generation,initial=$('prompt').value;
    if(action.kind==='projects'){
      await openProjects();
      if(fromPrompt&&epoch===generation&&initial===$('prompt').value){$('prompt').value='';grow()}
      return
    }
    if(!canDiscard())return;
    const original=$('source').value;
    const target=action.kind==='newProject'?(await api('/api/projects',{name:action.name})).project.id:action.target;
    if(epoch!==generation)return;
    if(action.kind==='newProject'&&original!==$('source').value&&!canDiscard())return;
    dirty=false;await switchTo(target,fromPrompt&&initial===$('prompt').value);
    if(target===id&&action.kind==='openProject')await board();
  }
  function taskCard(t,p){
    const done=t.stage==='hecha',wait=t.after&&p.items[t.after-1]?.stage!=='hecha';
    const next=p.next?.id===t.id;
    const box=el('article',undefined,'agendaCard '+t.stage+(next?' isNext':''));
    box.dataset.step=t.id;
    const over=!done&&t.due&&t.due*1000<=Date.now();
    const meta=['#'+t.id,t.reminder?'Aviso':'',next?'Siguiente':status[t.stage],!done&&t.priority!=='normal'?'Prioridad '+t.priority:''].filter(Boolean).join(' · ');
    box.append(el('small',meta,'agendaMeta'),el('strong',t.title));
    if(t.due)box.append(el('small',(over?'Venció · ':'Fecha · ')+date.format(t.due*1000),over?'accent':''));
    if(t.path)box.append(el('code',t.path+(t.marker?' · «'+t.marker+'»':'')));
    if(t.note)box.append(el('small',t.note));
    if(wait)box.append(el('small','Primero completa el paso #'+t.after));
    if(t.charge&&!done)box.append(el('small',t.charge==='connected'?'Requiere cargador conectado':'Requiere carga activa','powerLabel'));
    const actions=el('div',undefined,'agendaActions');
    if(t.charge&&!done){
      actions.append(btn('Comprobar carga',()=>DemAndroid.open('battery'),'secondary'));
      if(t.stage==='pendiente')actions.append(action('Quitar condición',':energia '+t.id+' quitar','light'));
    }
    if(!wait&&!t.reminder&&t.stage==='pendiente')actions.append(action('Ejecutar',':paso '+t.id,next?'primary':'secondary'));
    if(!wait&&t.path&&t.stage!=='aprobacion')actions.append(action('Verificar',':verifica '+t.id));
    if(!wait&&!done&&!t.path&&t.stage!=='aprobacion')actions.append(action('Marcar hecha',':hecha '+t.id));
    if(done||t.stage==='bloqueada'||t.stage==='revision')actions.append(action('Reabrir',':reabrir '+t.id,'light'));
    if(t.stage==='pendiente')actions.append(btn('Bloquear',()=>compose(':bloquear '+t.id+' '),'light'));
    if(over)actions.append(action('Posponer 1 h',':vence '+t.id+' en 1 hora','light'));
    if(t.stage==='aprobacion')actions.append(btn('Revisar propuesta',()=>{closeSheet();go('presence')},'secondary'));
    if(actions.childElementCount)box.append(actions);
    return box;
  }
  async function board(){
    const rows=await load(true),p=rows?.find(row=>row.id===id);if(!p)return;
    const head=el('section',undefined,'agendaHead');
    const progress=el('progress');progress.max=p.total||1;progress.value=p.done;
    progress.setAttribute('aria-label',count(p));
    head.append(el('small','PLAN DEL PROYECTO'),el('strong',p.name),progress,el('span',count(p)));
    if(p.focus)head.append(el('small','Último objetivo · '+p.focus));
    const actions=el('div',undefined,'agendaActions');
    actions.append(btn('Nueva tarea',()=>compose('Añade una tarea '),'secondary'),btn('Crear plan',()=>compose('Planifica '),'secondary'));
    const cards=[];
    if(!p.total)cards.push(el('p','Prueba «Planifica crear el archivo nota.txt con el texto Hola DEM» o «Recuérdame revisar la portada mañana a las 10:30».'));
    let group='';
    for(const t of p.items.filter(t=>t.stage!=='hecha')){
      if(t.group&&t.group!==group)cards.push(el('h3',t.group,'agendaGroup'));
      group=t.group;cards.push(taskCard(t,p));
    }
    if(p.done){
      const closed=el('details');
      closed.append(el('summary','Completadas · '+p.done),...p.items.filter(t=>t.stage==='hecha').map(t=>taskCard(t,p)));
      cards.push(closed);
    }
    sheet('Mi agenda',head,actions,...cards,btn('Objetivos y rutinas',()=>Missions.open(),'secondary'),btn('Todos los proyectos',openProjects,'light'));
  }
  notice.onclick=openProjects;
  document.addEventListener('visibilitychange',()=>{if(!document.hidden)refresh(true)});
  return {openProjects,board,refresh,navigate};
})();
