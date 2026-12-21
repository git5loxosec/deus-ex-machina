'use strict';
// Este archivo solo se sirve en el documento temporal y sin acceso a la sesión.
(()=>{
  const errors=new Set();
  const requests=/*PLAN42*/[];
  let proved=0;
  async function verify(find){
    for(const rule of requests){
      const item=find(rule.name);
      function check(ok,message){if(!ok)throw Error(rule.name+' · '+message)}
      if(rule.kind==='remove'){
        check(!item&&!document.querySelector('[data-dem-module="'+rule.name+'"]'),'No se retiró el módulo');
        proved++;continue;
      }
      check(item?.root?.isConnected,'El módulo solicitado no se montó');
      const {root,events,anchor}=item;
      check(item.target===rule.target&&item.placement===rule.placement,'No coincide el destino solicitado');
      if(['append','prepend'].includes(rule.placement))check(root.parentNode===anchor,'El contenedor no coincide');
      if(rule.placement==='before'||rule.placement==='after'){
        check(root.parentNode===anchor.parentNode&&!!(root.compareDocumentPosition(anchor)&(rule.placement==='before'?4:2)),'Posición incorrecta');
      }
      function reachable(button) {
        if (!button) return;
        const r=button.getBoundingClientRect();
        const x=r.left+r.width/2, y=r.top+r.height/2;
        check(r.width>0 && r.height>0 && r.left>=-1 && r.right<=innerWidth+1,
          'El botón no cabe en pantalla');
        check(button.contains(document.elementFromPoint(x,y)),
          'El centro del botón está tapado o fuera de pantalla');
        check(!button.disabled && !!(button.textContent.trim() || button.getAttribute('aria-label') || button.getAttribute('aria-labelledby') || button.title),
          'El botón debe tener un nombre accesible y estar habilitado');
      }
      if (rule.target === '#settings-modules') {
        document.getElementById('settings').click();
        try {
          const toggle=root.querySelector('button[aria-pressed]');
          if (toggle && (toggle.classList.contains('item') || events.some(event=>event.type==='theme'))) {
            const peer=document.querySelector('#sheetBody .item');
            const style=getComputedStyle(toggle);
            const reference=getComputedStyle(peer);
            for(const node of toggle.querySelectorAll('strong,small')){
              const ratio=window.DemVision.contrast?.(node);
              if(ratio!=null)check(ratio>=4.5,'Contraste insuficiente en el texto del interruptor');
            }
            check(toggle.getBoundingClientRect().height>=44 && toggle.scrollWidth<=toggle.clientWidth+1,
              'Control recortado o demasiado pequeño');
            check(['fontFamily','fontSize','borderRadius','minHeight','textAlign'].every(key=>style[key]===reference[key]),
              'El control debe conservar la tipografía, alineación y dimensiones de Ajustes');
          }
          root.scrollIntoView({block:'nearest',behavior:'instant'});
          reachable(root.querySelector('button'));
          const bounds=root.getBoundingClientRect();
          check(document.getElementById('sheet').open && bounds.width>0 && bounds.height>0,
            'El módulo debe estar visible dentro de Ajustes');
          check(bounds.left>=0 && bounds.right<=innerWidth+1,'El módulo de Ajustes desborda el panel');
        } finally {
          document.getElementById('sheet').close();
        }
      }
      const button=root.querySelector('button');
      if(rule.target!=='#settings-modules' && button?.getClientRects().length)reachable(button);
      if(rule.label)check(button?.textContent.includes(rule.label),'Falta la etiqueta solicitada');
      const last=(type,value)=>events.at(-1)?.type===type&&events.at(-1)?.value===value;
      if(rule.kind==='counter'){
        check(button?.textContent===rule.label+' 0','Inicio del contador incorrecto');
        const n=rule.number||0;
        for(let i=1;i<=Math.max(3,n+1);i++){
          button.click();
          check(button.textContent===rule.label+' '+i,'El contador falló en el toque '+i);
          const notices=events.filter(e=>e.type==='notify');
          const expected=n&&i>=n?1:0;
          check(notices.length===expected,'Cantidad de avisos incorrecta en el toque '+i);
          if(expected)check(notices[0].value===rule.value,'El aviso no coincide con la petición');
        }
      }else if(rule.kind==='menu'){
        const expected=rule.value.split(',');
        for(const [i,page] of expected.entries()){
          button.click();
          const menu=root.querySelector('dialog');
          check(menu?.open,'No se abrió el menú');
          menu.querySelectorAll('button')[i]?.click();
          check(!menu.open&&last('navigate',page),'Falta el destino '+page);
        }
      }else if(rule.kind==='navigation'||rule.kind==='command'){
        button.click();
        check(last(rule.kind==='navigation'?'navigate':rule.value.startsWith(':ejecutar ')?'ask':'run',rule.value),'Acción de botón incorrecta');
      }
      for(const step of rule.checks){
        const nodes=root.querySelectorAll(step.selector),el=nodes[0],count=events.length;
        if(step.click){check(nodes.length===1,'Elige un control único en el paso '+step.part);el.click();await Promise.resolve()}
        let value;
        switch(step.expect){
          case 'count':value=nodes.length;break;
          case 'open':value=el?.closest('details,dialog')?.open;break;
          case 'text':value=el?.textContent.trim();break;
          case 'value':value=el?.value;break;
          case 'checked':value=el?.checked;break;
          case 'event': {
            // Wait for the requested event from this interaction. Other events
            // such as notifications may accompany it without replacing it.
            const matches=event=>{
              if(event.type===step.value)return true;
              // ui.apply is a transport for typed Studio operations. Only a
              // matching operation in its payload proves the requested event.
              if(event.type!=='apply')return false;
              const operations=Array.isArray(event.value)?event.value:[event.value];
              return operations.some(op=>op?.op===step.value&&
                (op.op!=='theme'||['background','surface','text','accent'].some(key=>/^#[\da-f]{6}$/i.test(op[key]||''))));
            };
            const deadline=performance.now()+350;
            while(!events.slice(count).some(matches)&&performance.now()<deadline){
              await new Promise(resolve=>setTimeout(resolve,25));
            }
            value=(events.slice(count).some(matches)?step.value:undefined)
              ?? (events.length>count?events.at(-1)?.type:undefined);
            break;
          }
        }
        const eventName=name=>name===undefined?'ninguno':
          ['apply','theme','style','scene','palette','notify','navigate','ask','run','undo','redo'].includes(name)?name:'otro tipo';
        const detail=step.expect==='event'?' · se esperaba '+eventName(step.value)+', se observó '+eventName(value):'';
        check(value!==undefined&&String(value)===step.value,'No se cumplió la parte '+step.part+' · '+step.expect+detail);
      }
      proved++;
    }
  }
  function fault(message){if(errors.size<6)errors.add(String(message).replace(/\s+/g,' ').slice(0,180))}
  addEventListener('error',e=>fault(e.message||('No se pudo cargar '+(e.target?.tagName||'un recurso'))),true);
  addEventListener('unhandledrejection',e=>fault(e.reason?.message||'Fallo asíncrono'));
  addEventListener('load',async()=>{
    try{
      await window.demPreviewReady;
      const overlay=await new Promise(resolve=>{
        const t=setTimeout(()=>resolve(null),2500);
        function on(e){
          if(e.source!==parent||e.data?.type!=='dem.lab.look')return;
          removeEventListener('message',on);clearTimeout(t);resolve(e.data);
        }
        addEventListener('message',on);parent.postMessage({type:'dem.lab.ready'},'*');
      });
      if(!overlay?.look||!window.DEM?.renderTrial)fault('Sin apariencia para la prueba');
      else await window.DEM.renderTrial(overlay.look,overlay.assertions);
      await new Promise(r=>setTimeout(r,100));
      if(requests.length)await window.DemRuntime.exercise(verify);
      await window.DemRuntime.test();
      for(const issue of window.DemRuntime.faults())fault(issue);
      if(window.demPreviewError)fault('extension.js · '+window.demPreviewError);
      if(!window.DEM?.ui || !window.Lab || !window.Universe)fault('Studio no se inició');
      const byId=id=>document.getElementById(id);
      for(const id of ['nav','presence','terminal','memory','preview','code','prompt','send','source','livePanel','history','sheet']){
        if(!byId(id))fault('Falta #'+id);
      }
      if((byId('nav')?.querySelectorAll('[data-page]').length||0)!==5)fault('Faltan vistas de navegación');
      const size=innerWidth;
      const panels=['presence','terminal','memory','preview','code'].map(byId).filter(Boolean);
      const shown=panels.map(n=>n.hidden);
      try{
        for(const panel of panels){
          for(const n of panels)n.hidden=n!==panel;
          for(const issue of window.DemRuntime.faults())fault(issue);
          for(const node of [panel,panel.querySelector('.bar'),panel.querySelector('form')]){
            if(node&&node.scrollWidth>node.clientWidth+2)fault('Desbordamiento en '+panel.id+' · '+Math.ceil(node.scrollWidth-node.clientWidth)+' px');
          }
        }
      }finally{panels.forEach((n,i)=>n.hidden=shown[i])}
      for(const n of [document.documentElement,document.body,document.querySelector('header'),byId('welcome'),byId('presence'),byId('nav'),document.querySelector('.composer')]){
        if(n&&n.scrollWidth>n.clientWidth+2)fault('Desbordamiento en '+(n.id||n.className||n.tagName)+' · '+Math.ceil(n.scrollWidth-n.clientWidth)+' px');
      }
      for(const id of ['brand','send','prompt','nav']){
        const n=byId(id),b=n?.getBoundingClientRect();
        if(!b||!b.width||!b.height||getComputedStyle(n).visibility==='hidden')fault('Control oculto · '+id);
        else if(b.left< -1||b.right>size+1||b.bottom>innerHeight+1||b.top< -1)fault('Control fuera de pantalla · '+id);
      }
      for(const key of window.DemVision.blocked())fault('Control tapado · '+key);
      if(window.DemVision.raster()?.painted===0)fault('El fondo generado está vacío');
      for(const issue of window.Missions.health())fault(issue);
    }catch(e){fault(e.message)}
    parent.postMessage({type:'dem.lab.report',width:innerWidth,proved,errors:[...errors]},'*');
  },{once:true});
})();
