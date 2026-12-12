'use strict';
window.Missions=(()=>{
  const triggers={manual:'Solo cuando la ejecute',open:'Al abrir el proyecto',portrait:'Al girar a vertical',landscape:'Al girar a horizontal'};
  const query=()=>api(P('/missions'));
  const send=b=>api(P('/missions'),b);
  let last='',timer,openTimer,epoch=0;
  function health(){
    const problems=[];
    if(page!=='presence'||document.hidden&&!inLab)return problems;
    for(const key of ['prompt','send']){
      const node=$(key);if(!node){problems.push('Falta '+key);continue}
      const b=node.getBoundingClientRect(),s=getComputedStyle(node);
      if(b.width<12||b.height<12||s.visibility==='hidden'||Number(s.opacity)<.1||s.pointerEvents==='none')problems.push('No interactivo · '+key);
      else if(b.left< -1||b.right>innerWidth+1||b.top< -1||b.bottom>innerHeight+1)problems.push('Fuera de pantalla · '+key);
      else if(!$('sheet')?.open&&!$('livePanel')?.open){
        const top=document.elementFromPoint(b.left+b.width*.5,b.top+b.height*.5);
        if(top&&!node.contains(top)&&top!==$('toast'))problems.push('Control cubierto · '+key);
      }
    }
    return problems;
  }
  function compare(node,rule={},text){
    if(text!=null && (node.id==='prompt'?node.placeholder:node.textContent).trim()!==text.trim())return 'No coincide el texto';
    const s=getComputedStyle(node);
    for(const [property,expected] of Object.entries(rule)){
      const actual=s.getPropertyValue(property);
      if(/^#[0-9a-f]{6}$/i.test(expected)){
        const color='rgb('+expected.slice(1).match(/../g).map(x=>parseInt(x,16)).join(', ')+')';
        if(color!==actual)return 'No coincide '+property+' · '+actual;
      }
      if(/^-?\d+px$/.test(expected)&&!(expected==='0px'&&property==='letter-spacing'&&actual==='normal')&&!['padding','gap'].includes(property)&&parseFloat(actual)!==parseFloat(expected))return 'No coincide '+property+' · '+actual;
    }
    return '';
  }
  function criteria(r,box){
    if(!r.criteria?.length)return;
    const list=el('ul',undefined,'aims');
    for(const entry of r.criteria){
      const li=el('li',entry),color=entry.match(/^([A-Za-z]+) · (#[0-9A-F]{6})$/i);
      if(color&&r.ui_focus==='palette'){li.className='swatch';li.style.setProperty('--chip',color[2])}
      list.append(li);
    }
    box.append(list);
  }
  function field(name,n){
    const l=el('label',name,'missionField');l.append(n);n.setAttribute('aria-label',name);return l;
  }
  function create(text='',routine=null){
    const name=el('input'),task=el('textarea'),event=el('select');
    name.id='routeName';task.id='routeTask';event.id='routeEvent';
    name.placeholder='Modo noche';name.maxLength=40;name.value=routine?.name||'';name.disabled=!!routine;
    task.rows=3;task.maxLength=500;task.placeholder='Pon un fondo de aurora con partículas';task.value=text;
    for(const [value,label] of Object.entries(triggers))event.append(new Option(label,value));
    event.value=routine?.event||'manual';
    const run=btn('Guardar rutina',async()=>{
      if(!name.value.trim()||!task.value.trim())return toast('Indica un nombre y una instrucción.');
      if(!routine&&(await query()).routines.some(x=>x.name===name.value.trim()))return toast('Ya existe una rutina con este nombre. Pulsa Editar.');
      await send({op:'save',name:name.value.trim(),task:task.value.trim(),event:event.value});await open();
    },'primary');run.id='routeSave';
    sheet(routine?'Editar rutina':'Nueva rutina',el('p','La instrucción se interpreta en el dispositivo. Solo se admiten cambios visuales reversibles. El diseño se comparte entre las pestañas de DEM.'),
      field('Nombre',name),field('Instrucción visual',task),field('Activación',event),run,btn('Volver',open,'secondary'));
  }
  async function launch(command){
    if(active||pending||sending||$('prompt').value.trim()||attachment)return toast('Termina la tarea o guarda tu mensaje antes de continuar.');
    closeSheet();await submit(command);
  }
  async function open(){
    const g=generation,data=await query();if(g!==generation)return;
    const root=el('div',undefined,'missions');
    const report=health();
    const overview=el('div',undefined,'missionOverview');
    overview.append(el('small',proj.name+'  /  '+innerWidth+' × '+innerHeight),
      el('strong',data.goals.length?data.goals.length+' por retomar':'Objetivos al día'),
      el('span',report.length?report.join(' · '):page==='presence'?'Entrada y envío accesibles':'Vista · '+$('nav').querySelector('[aria-current]')?.textContent));
    root.append(overview);
    if(data.goals.length){
      root.append(el('h3','Por retomar'));
      for(const goal of data.goals){
        const b=el('div',undefined,'missionCard');
        b.append(el('small',states[goal.status]+' · '+goal.steps+' pasos registrados'),el('strong',goal.task),el('p',goal.note));
        if(goal.status==='waiting'){
          b.append(btn('Responder',()=>{if($('prompt').value)return toast('Conservé tu mensaje.');closeSheet();fillPrompt(':responder '+goal.id+' ')},'secondary'));
        }else b.append(btn('Retomar',()=>launch(':continue '+goal.id),'secondary'));
        b.append(btn('Archivar',async()=>{await send({op:'dismiss',name:goal.id});await open()},'light'));
        root.append(b);
      }
    }
    const add=btn('Nueva rutina',()=>create(),'primary');add.id='newRoutine';
    root.append(row(el('h3','Rutinas'),add));
    if(!data.routines.length){
      const card=el('div',undefined,'missionCard');
      card.append(el('strong','Un gesto, varios cambios'),el('p','Combina fondo, efectos y controles. Elige cuándo aplicar el diseño.'),
        btn('Probar ejemplo',()=>create('Pon un fondo de aurora con partículas y cambia el botón de enviar a turquesa'),'secondary'));
      root.append(card);
    }
    for(const routine of data.routines){
      const card=el('div',undefined,'missionCard'),name=routine.name;
      const toggle=btn(routine.enabled?'Pausar':'Activar',async()=>{await send({op:'toggle',name,enabled:!routine.enabled});await open()},'secondary');
      const run=btn('Ejecutar',()=>launch(':hacer '+name),'accent');run.disabled=!routine.enabled;
      const edit=btn('Editar',()=>create(routine.task,routine),'secondary');
      const del=btn('',()=>confirmAction('Quitar rutina','Se retirará «'+name+'» de este proyecto.',()=>send({op:'delete',name}),'Quitar'),'light');
      del.setAttribute('aria-label','Quitar '+name);del.append(icon('trash'));
      card.append(el('small',routine.enabled?triggers[routine.event]:'Pausada'),el('strong',name),el('p',routine.task),row(run,toggle,edit,del));root.append(card);
    }
    root.append(el('h3','Módulos de Studio'));
    if(!data.modules.length)root.append(el('p','Los bloques de HTML, CSS y JavaScript con nombre aparecerán aquí.'));
    for(const mod of data.modules)root.append(item('code',mod.name,mod.path+' · revisar retirada',()=>launch(':quitar '+mod.name)));
    sheet('Misiones',root);
  }
  async function fire(event,revision){
    if(revision!==epoch||demo||window.demSafe||document.hidden)return;
    const g=generation;
    const data=await query();
    const jobs=data.routines.filter(r=>r.enabled&&r.event===event);
    for(const job of jobs){
      if(revision!==epoch||g!==generation||document.hidden||active||pending||sending||$('sheet').open||$('livePanel').open||dirty)return;
      const state=await api(P('/missions'),{op:'execute',name:job.name,event,client:DEM.client});
      if(g!==generation)return;
      if(state.changed)toast('Rutina · '+job.name);
    }
  }
  const axis=()=>innerWidth>innerHeight?'landscape':'portrait';
  function entered(){
    last=axis();const revision=++epoch;
    clearTimeout(openTimer);clearTimeout(timer);openTimer=setTimeout(()=>fire('open',revision).catch(err=>toast(err.message)),550);
  }
  window.addEventListener('resize',()=>{
    if(demo||!last||document.hidden||document.activeElement?.matches('input,textarea'))return;
    clearTimeout(timer);
    timer=setTimeout(()=>{
      const now=axis();
      if(last!==now){last=now;fire(now,++epoch).catch(err=>toast(err.message))}
      const issues=health();
      if(issues.length)toast('Revisa el diseño · '+issues.join(' · '));
    },500);
  });
  $('missionsOpen').onclick=open;
  return Object.freeze({open,create,criteria,health,compare,entered});
})();
