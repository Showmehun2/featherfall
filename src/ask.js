/* Asks src/keeper.js in the page, and in its frames from the same site: true or false. */
(()=>{
const ask=w=>{
  const answer={};
  try{w.dispatchEvent(new CustomEvent('__EVENT__',{detail:answer}))}catch(e){return false}
  return !!answer.keep||Array.from({length:w.length},(_,i)=>w[i]).some(ask);
};
return ask(window);
})()
