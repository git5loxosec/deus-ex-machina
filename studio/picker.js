(()=>{
'use strict';
const esc=CSS.escape, tag=e=>e.localName;
function selector(el){
  const parts=[];
  while(el && el.nodeType===1 && parts.length<8){
    if(el.id){parts.unshift('#'+esc(el.id));break;}
    let seg=tag(el);
    const sibs=el.parentElement?[...el.parentElement.children].filter(c=>tag(c)===tag(el)):[];
    if(sibs.length>1)seg+=':nth-of-type('+(1+sibs.indexOf(el))+')';
    parts.unshift(seg);
    el=el.parentElement;
  }
  return parts.join(' > ');
}
const overlay=document.createElement('div');
overlay.style.cssText='position:fixed;pointer-events:none;z-index:2147483647;outline:2px solid #ff713d;background:#ff713d26;border-radius:4px;display:none';
document.documentElement.append(overlay);
function highlight(el){
  const box=el.getBoundingClientRect();
  Object.assign(overlay.style,{display:'block',left:box.x+'px',top:box.y+'px',width:box.width+'px',height:box.height+'px'});
}
window.addEventListener('pointerover',e=>highlight(e.target),true);
window.addEventListener('click',e=>{
  e.preventDefault();e.stopImmediatePropagation();
  const el=e.target,style=getComputedStyle(el),box=el.getBoundingClientRect();
  highlight(el);
  parent.postMessage({type:'dem.pick',selector:selector(el),label:(el.getAttribute('aria-label')||el.textContent||'').trim().slice(0,70),
    style:Math.round(box.width)+' × '+Math.round(box.height)+' px · '+style.fontSize+' · '+style.color+' · '+style.backgroundColor},'*');
},true);
})();
