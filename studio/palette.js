'use strict';
// El comprobante se obtiene del DOM de esta pestaña después del render.
window.DemPalette=(()=>{
  let pair=null;
  const channels=c=>[1,3,5].map(i=>parseInt(c.slice(i,i+2),16));
  function ink(c){
    const [r,g,b]=channels(c).map(v=>v/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4);
    return r*.2126+g*.7152+b*.0722>.179?'#000000':'#ffffff';
  }
  function render(look){
    const {accent:a,secondary:b}=look.colors;
    const on=!!(a&&b),style=document.documentElement.style;
    document.body.toggleAttribute('data-palette',on);
    pair=on?[a,b]:null;
    if(on){
      style.setProperty('--secondary',b);
      style.setProperty('--on-accent',ink(a));
      style.setProperty('--on-secondary',ink(b));
    }else for(const v of ['--secondary','--on-accent','--on-secondary'])style.removeProperty(v);
  }
  function measure(sel,prop){
    const n=document.querySelector(sel);
    if(!n)return null;
    const box=n.getBoundingClientRect(),s=getComputedStyle(n);
    if(box.width<1||box.height<1||box.bottom<=0||box.top>=innerHeight||box.right<=0||box.left>=innerWidth||s.visibility!=='visible')return null;
    if(n.checkVisibility&&!n.checkVisibility({checkOpacity:true,checkVisibilityCSS:true}))return null;
    if(prop==='borderTopColor'&&!parseFloat(s.borderTopWidth))return null;
    if(prop==='backgroundColor'&&s.backgroundImage!=='none')return null;
    const rgb=s[prop].match(/^rgb\((\d+),\s*(\d+),\s*(\d+)\)$/);
    return rgb?'#'+rgb.slice(1).map(x=>(+x).toString(16).padStart(2,'0')).join('').toUpperCase():null;
  }
  function sample(){
    if(!pair)return null;
    const primary=measure('#send','backgroundColor'),secondary=measure('#plus','backgroundColor');
    return primary&&secondary&&primary===measure('#brand svg','color')&&secondary===measure('.composer','borderTopColor')?[primary,secondary]:null;
  }
  return Object.freeze({render,sample,colors:()=>pair});
})();
