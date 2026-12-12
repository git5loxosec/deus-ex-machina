'use strict';
// Estado y comprobaciones observables de una tarea.
window.DemPlan=(()=>{
  function render(r,block){
    const goal=r.objective;
    if(!goal?.phases?.length)return;
    const tested=goal.observations?.length||0;
    const active=r.lab?.phase==='activated' && r.status==='done';
    const stage=active?3:r.lab?2:r.steps.length?1:0;
    const panel=el('details',undefined,'demPlan');
    const line=el('summary');
    const title=active?'Verificación completada':r.status==='partial'?'Revisión pendiente':r.status==='failed'?'Plan interrumpido':'Plan de trabajo';
    line.append(el('strong',title),el('span',goal.destination==='dem-studio'?'Studio':goal.destination==='dem-core'?'Núcleo':'Proyecto'));
    panel.append(line);
    const seq=el('ol');
    for(const [i,phase] of goal.phases.entries()){
      const step=el('li',phase);
      step.dataset.state=i<stage||active?'complete':i===stage?'current':'future';
      seq.append(step);
    }
    panel.append(seq);
    if(goal.parts.length>1){
      panel.append(el('strong','Requisitos de la petición'));
      const items=el('ol',undefined,'planParts');
      for(const part of goal.parts)items.append(el('li',part));
      panel.append(items);
    }
    if(tested){
      panel.append(el('strong','En la copia de prueba'));
      for(const result of goal.observations)panel.append(el('p',result));
    }
    if(goal.needs_review)panel.append(el('p','El comportamiento necesita comprobación adicional.'));
    block.append(panel);
  }
  return Object.freeze({render});
})();
