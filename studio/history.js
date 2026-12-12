'use strict';
// Estado efímero de la paginación, independiente de la memoria de cada proyecto.
window.DemHistory=(()=>{
  let expanded=false,more=false,pending=null;
  function reset(){
    expanded=false;more=false;pending=null;
    $('older').disabled=false;
  }
  function accept(data,old){
    const first=data.runs[0];
    const offset=expanded&&first?old.findIndex(r=>r.id===first.id):-1;
    if(offset<0){
      expanded=false;
      more=data.more;
      return data.runs;
    }
    // Los turnos terminados son inmutables. Un cambio en la cola no invalida las páginas previas.
    if(!offset)more=data.more;
    return old.slice(0,offset).concat(data.runs);
  }
  function update(list,render){
    const host=$('history'),button=$('older');
    show('older',!!more);
    const answered=new Set();
    for(const turn of list)if(turn.resume_id&&!working(turn))answered.add(turn.resume_id);
    const existing=new Map();
    for(const item of host.children)if(item.dataset.task)existing.set(item.dataset.task,item);
    // No volver a construir todo el DOM al entrar una nueva respuesta.
    const ids=new Set(list.map(r=>r.id));
    for(const [key,node] of existing)if(!ids.has(key))node.remove();
    let position=host.firstElementChild;
    for(const turn of list){
      const resolved=answered.has(turn.id),last=turn===list.at(-1);
      const stamp=[turn.status,turn.updated,turn.rounds,turn.lab?.serial,last,resolved].join('/');
      let node=existing.get(turn.id);
      if(!node||node.dataset.paint!==stamp||working(turn)||turn.status==='pending'){
        const next=render(turn,resolved);
        next.dataset.paint=stamp;
        if(node){
          if(node===position)position=next;
          node.replaceWith(next);
        }
        node=next;
      }
      if(node!==position)host.insertBefore(node,position);
      position=node.nextElementSibling;
    }
    button.disabled=!!pending;
  }
  async function older(){
    const before=runs[0]?.id;
    if(!before||!more||pending)return;
    const job=pending={before,generation,cursor:taskCursor};
    $('older').disabled=true;
    try{
      const batch=await api(P('/state')+'?before='+encodeURIComponent(before));
      if(job!==pending||job.generation!==generation||runs[0]?.id!==before)return;
      if(batch.cursor!==job.cursor||job.cursor!==taskCursor){await sync(true);return}
      more=batch.more;
      if(batch.runs.length){
        expanded=true;
        runs=batch.runs.concat(runs);
        paint(true);
      }else show('older',false);
    }finally{
      if(job===pending){pending=null;$('older').disabled=false}
    }
  }
  return Object.freeze({accept,reset,paint:update,older});
})();
