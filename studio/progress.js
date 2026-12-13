'use strict';
// Las acciones se asocian al último turno y al proyecto que las dibujó.
window.DemProgress=(()=>{
  const drafts=new Map();
  function leave(key,submitted){
    const raw=$('prompt').value;
    if(!submitted){
      if(raw.trim()&&!attachment)drafts.set(key,raw);
      else drafts.delete(key);
    }
  }
  function enter(key,restore){
    if(restore&&drafts.has(key)){
      $('prompt').value=drafts.get(key);
      drafts.delete(key);
    }
    grow();
  }
  function forget(key){drafts.delete(key)}
  function attach(run,article){
    if(demo||run!==runs.at(-1)||working(run)||run.status==='pending')return;
    const project=id,epoch=generation;
    const actions=el('div',undefined,'turnActions');
    function current(){
      return epoch===generation&&id===project&&run.id===runs.at(-1)?.id&&!active&&!pending&&!sending;
    }
    function send(command){
      if(!current()){toast('El proyecto cambió. Revisa el último mensaje.');return}
      if(attachment||$('prompt').value.trim()){toast('Conservé tu borrador. Envíalo antes de seguir.');return}
      return submit(command);
    }
    if(run.status==='waiting'&&run.need==='destination'){
      actions.append(btn('En este chat',()=>send('En este chat'),'secondary'),
                     btn('En mi proyecto',()=>send('En mi proyecto'),'secondary'));
    }
    if(run.status==='done'&&run.next_task){
      const task=run.next_task;
      const next=btn('',()=>send(':paso '+task.id),'nextTask');
      const words=el('span');
      words.append(el('small','Ejecutar paso #'+task.id),el('strong',task.title));
      next.append(words,icon('arrow'));actions.append(next);
    }
    if(run.status==='done'&&run.version&&id!=='dem-studio'&&id!=='dem-core'){
      const paths=Object.entries(run.revisions||{}).filter(([,hash])=>hash!=='new');
      if(paths.length===1){
        const path=paths[0][0];
        const view=btn('Abrir '+path,async()=>{
          if(!current()||!canDiscard())return;
          currentVersion='';dirty=false;
          await go('code');
          if(current()&&!dirty)await openFile(path);
        },'secondary turnFile');
        actions.append(view);
      }
    }
    if(actions.childElementCount)article.append(actions);
  }
  return {attach,leave,enter,forget};
})();
