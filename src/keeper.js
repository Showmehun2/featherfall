/* Every page starts with this. It notes where the person typed, and answers when asked
   whether closing the tab would lose something. __EVENT__ is another word at every start, so
   that pages cannot listen for it. tests/ui/run.js tries it in Chromium. */
(()=>{
const where=[],seen=new WeakSet();
addEventListener('input',e=>{
  if(!e.isTrusted)return;
  const t=e.composedPath()[0];
  if(!t||seen.has(t))return;
  seen.add(t);
  /* What was typed to search for something is no loss. */
  if(t.closest?.('[role=search]')||t.getAttribute?.('role')==='searchbox')return;
  if(t.tagName==='INPUT'&&(/^(search|checkbox|radio|range|color|file)$/.test(t.type)||t.getAttribute('role')==='combobox'||/^(q|s|query|search|search_query)$/i.test(t.name)))return;
  where.push(new WeakRef(t));
},true);
addEventListener('__EVENT__',e=>{
  const typed=where.some(r=>{const t=r.deref();return t?.isConnected&&String((t.isContentEditable?t.textContent:t.value)??'').trim()!=='';});
  /* A long video left part of the way. */
  const watching=[...document.querySelectorAll('video')].some(v=>v.currentTime>5&&!v.ended&&v.duration>90&&v.duration<Infinity);
  if(typed||watching)e.detail.keep=true;
});
})();
