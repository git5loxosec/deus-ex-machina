'use strict';
// Las medidas pertenecen a la pestaña que emite el recibo. No se envían imágenes ni texto.
window.DemVision=(()=>{
  function drawn(node){
    if(!node||!node.isConnected||!node.getClientRects().length)return false;
    for(let el=node;el;el=el.parentElement){
      const style=getComputedStyle(el);
      if(style.visibility!=='visible'||style.display==='none'||Number(style.opacity)===0)return false;
    }
    return true;
  }
  function sample(){
    const layer=document.getElementById('universe');
    const art=document.getElementById('wallArt');
    const timeline=document.getElementById('timeline');
    const fx=document.getElementById('wallMotion');
    if(!layer||!art||!timeline)return null;
    const r=art.getBoundingClientRect(),css=getComputedStyle(timeline);
    const blur=css.backdropFilter||css.webkitBackdropFilter||'none';
    const free=!/blur\(/.test(blur)&&['none','blur(0px)'].includes(css.filter||'none');
    const clear=free&&css.backgroundImage==='none'&&/^(transparent|rgba\([^)]*,\s*0(?:\.0+)?\))$/.test(css.backgroundColor);
    const visible=drawn(art)&&art.width>0&&art.height>0&&art.dataset.ready==='yes'&&
      r.left<=1&&r.top<=1&&r.right>=innerWidth-1&&r.bottom>=innerHeight-1;
    const filter=getComputedStyle(art).filter;
    const light=filter.match(/^brightness\(([0-9.]+)\)$/);
    const dim=light?Math.round(100*(1-Number(light[1]))):null;
    const motion=!!(fx&&fx.width&&fx.height&&drawn(fx));
    return {wallpaper:layer.dataset.wallpaper||'none',effect:layer.dataset.effect||'none',
      motion_visible:motion,measured_dim:dim!==null&&dim>=0&&dim<=100?dim:null,
      visible,clear,blurred:!free,timeline:drawn(timeline)};
  }
  function render(look){
    document.body.classList.toggle('demClearChat',!!look.clear_chat);
  }
  return Object.freeze({sample,render});
})();
