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
  // Una columna de la obra generada, sin acceder a fotos ni enviar píxeles.
  function spectrum(art){
    try{
      const start=Math.floor(art.height*.2);
      const line=art.getContext('2d').getImageData(Math.floor(art.width/2),start,1,Math.ceil(art.height*.16)).data;
      return [[255,67,95],[255,150,59],[255,233,92],[59,244,158],[34,217,255],[82,103,255],[186,107,255]].every((rgb,k)=>{
        const y=Math.floor(art.height*(.70-.49*(.99-.04*k)))-start;
        return line[4*y+3]===255&&rgb.every((v,i)=>Math.abs(v-line[4*y+i])<54);
      });
    }catch{return false}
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
      art.dataset.viewport===innerWidth+'x'+innerHeight&&
      r.left<=1&&r.top<=1&&r.right>=innerWidth-1&&r.bottom>=innerHeight-1;
    const filter=getComputedStyle(art).filter;
    const light=filter.match(/^brightness\(([0-9.]+)\)$/);
    const dim=light?Math.round(100*(1-Number(light[1]))):null;
    const motion=!!(fx&&fx.width&&fx.height&&drawn(fx));
    const heading=document.querySelector('header');
    return {wallpaper:layer.dataset.wallpaper||'none',effect:layer.dataset.effect||'none',
      spectrum:!!heading&&document.body.hasAttribute('data-spectrum')&&getComputedStyle(heading,'::after').backgroundImage.includes('linear-gradient'),
      rainbow:visible&&layer.dataset.wallpaper==='rainbow'&&spectrum(art)&&light!==null,
      motion_visible:motion,measured_dim:dim!==null&&dim>=0&&dim<=100?dim:null,
      visible,clear,blurred:!free,timeline:drawn(timeline)};
  }
  // Fixed grid on generated artwork only. No photo, image bytes or coordinates leave the tab.
  function raster(){
    const layer=document.getElementById('universe'),art=document.getElementById('wallArt');
    const kind=layer?.dataset.wallpaper;
    if(!kind||kind==='none'||kind.startsWith('photo')||!drawn(art)||art.dataset.ready!=='yes')return null;
    try{
      const grid=document.createElement('canvas');grid.width=16;grid.height=12;
      const ctx=grid.getContext('2d',{willReadFrequently:true});
      ctx.drawImage(art,0,0,16,12);
      const bytes=ctx.getImageData(0,0,16,12).data;
      let count=0,low=255,high=0;
      for(let i=0;i<bytes.length;i+=4){
        if(bytes[i+3]<16)continue;
        const l=Math.round((54*bytes[i]+183*bytes[i+1]+19*bytes[i+2])/256);
        count++;low=Math.min(low,l);high=Math.max(high,l);
      }
      return {painted:count,range:count?high-low:0};
    }catch{return null}
  }
  function blocked(){
    const result=[];
    if(document.querySelector('dialog[open],[aria-modal=true]:not([hidden])'))return result;
    for(const id of ['send','prompt']){
      const n=document.getElementById(id);
      if(!drawn(n)||n.disabled)continue;
      const b=n.getBoundingClientRect();
      if(b.width<1||b.height<1)continue;
      const free=[.25,.5,.75].some(x=>{
        const onTop=document.elementFromPoint(b.left+x*b.width,b.top+b.height/2);
        return onTop&&n.contains(onTop);
      });
      if(!free)result.push(id);
    }
    return result;
  }
  // Fixed control inventory only; never collect text, images, inputs or coordinates.
  function layout(lookup){
    const controls={};
    for(const key of ['header','nav','composer','send','command','shellSubmit','saveFile']){
      const node=lookup(key);
      if(!drawn(node))continue;
      const r=node.getBoundingClientRect();
      if(r.width<=0||r.height<=0)continue;
      controls[key]=r.left>=-1&&r.top>=-1&&r.right<=innerWidth+1&&r.bottom<=innerHeight+1;
    }
    return {document_width:document.documentElement.scrollWidth,controls,blocked:blocked(),raster:raster()};
  }
  function render(look){
    document.body.toggleAttribute('data-spectrum',!!look.spectrum);
    document.body.classList.toggle('demClearChat',!!look.clear_chat);
  }
  return Object.freeze({sample,layout,render,blocked,raster});
})();
