let cachedRegistry = null;
export async function fetchRegistry() {
  const api = await fetch('/api/workspace.json').then(response=>response.json());
  const entries=await Promise.all(Object.entries(api.components ?? {}).map(async ([name,file]) => {
    const url='/ws/'+file;
    const response=await fetch(url);
    if(!response.ok) throw new Error('Cannot read '+url);
    let link=document.querySelector(`[data-yio-comp-style="${name}"]`);
    if(!link) {
      link=document.createElement('link');
      link.rel='stylesheet';
      link.href='/yio-preview/comp-style/'+name+'.css';
      link.setAttribute('data-yio-comp-style',name);
      const anchor=[...document.head.children].find(el=>(el.tagName==='STYLE'||el.rel==='stylesheet')&&!el.hasAttribute('data-yio-preview')&&!el.hasAttribute('data-yio-comp-style'));
      document.head.insertBefore(link,anchor??null);
    }
    return [name,{src:await response.text(),url}];
  }));
  cachedRegistry=Object.fromEntries(entries);
  return cachedRegistry;
}
export function expandComponentsNow(){if(cachedRegistry) expandComponents(cachedRegistry);}
export {expandComponents};
