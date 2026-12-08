import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';

function fixture(storage=new Map()) {
  const listeners=new Map(), actions=[];
  const localStorage={getItem:key=>storage.get(key)??null,setItem:(key,value)=>storage.set(key,value)};
  const document={activeElement:null,documentElement:{lang:'en'}};
  class Node {
    constructor(){this.children=[];this.dataset={};this.value='';this.hidden=true;this.attributes={};}
    addEventListener(type,fn){this.listeners??={};this.listeners[type]=fn;}
    setAttribute(k,v){this.attributes[k]=v;}
    getAttribute(k){return k==='src'?this.src:this.attributes[k];}
    replaceChildren(){this.children=[];}
    append(...nodes){this.children.push(...nodes);}
    contains(node){return this.children.includes(node);}
    focus(){document.activeElement=this;}
  }
  const nodes=new Map(['#search','#recent','#search-form','#submit','#empty','#error-text','#error','#retry','.content','#private-notice','#private-title','#private-body'].map(id=>[id,new Node()]));
  document.querySelector=id=>nodes.get(id);document.createElement=()=>new Node();
  const window={addEventListener:(t,fn)=>listeners.set(t,fn),dispatchEvent:event=>actions.push(event.detail)};
  runInNewContext(readFileSync('public/new-tab/page.js','utf8'),{window,document,localStorage,CustomEvent:class {constructor(type,init){this.type=type;this.detail=init.detail;}}});
  const labels=JSON.parse(readFileSync('src/lib/i18n/catalogs/en/newtab.json','utf8'));
  const update=patch=>listeners.get('spark-new-tab')({detail:{labels,preferences:{language:'en',engine:'google'},sites:[],error:false,autofocus:true,...patch}});
  const emit=(type,event={})=>listeners.get(type)?.(event);
  return {document,nodes,actions,update,storage,emit};
}

test('new tab submits only nonempty input and opens recent sites with safe text and local icons',()=>{
  const f=fixture();const input=f.nodes.get('#search');
  f.update({sites:[{site_key:'example.test',domain:'example.test',title:'<img src=x onerror=alert(1)>',url:'https://example.test/last?q=a%26b',icon:'https://remote.test/icon.png'}]});
  assert.equal(f.document.activeElement,input);
  const card=f.nodes.get('#recent').children[0];
  assert.equal(card.children[0].src,'/new-tab/site-fallback.svg');
  assert.equal(card.children[0].width,24);
  assert.equal(card.children[1].textContent,'example.test');
  assert.equal(card.children[2].textContent,'<img src=x onerror=alert(1)>');
  card.listeners.click();assert.equal(f.actions[0].action,'visit');assert.equal(f.actions[0].site_key,'example.test');assert.equal(f.actions[0].input,'https://example.test/last?q=a%26b');
  input.value='   ';f.nodes.get('#search-form').listeners.submit({preventDefault(){}});assert.equal(f.actions.length,1);
  input.value='  rust & svelte  ';f.nodes.get('#search-form').listeners.submit({preventDefault(){}});
  assert.equal(f.actions.at(-1).action,'navigate'); assert.equal(f.actions.at(-1).input,'rust & svelte');
});

test('history refresh and errors preserve draft and focus, clear cards, and allow retry',()=>{
  const f=fixture();const input=f.nodes.get('#search'),recent=f.nodes.get('#recent');
  const sites=[{site_key:'one.test',domain:'one.test',title:'One',url:'https://one.test'}];f.update({sites});
  input.value='unfinished input';recent.children[0].focus();const original=recent.children[0];
  f.update({sites});assert.equal(recent.children[0],original);assert.equal(f.document.activeElement,original);
  sites[0].icon='data:image/png;base64,aGVsbG8=';f.update({sites});
  const image=recent.children[0].children[0];assert.equal(image.src,sites[0].icon);assert.equal(f.document.activeElement,recent.children[0]);
  image.listeners.error();assert.equal(image.src,'/new-tab/site-fallback.svg');
  f.update({error:true,sites:null});assert.equal(input.value,'unfinished input');assert.equal(f.nodes.get('#error').hidden,false);
  f.nodes.get('#retry').listeners.click();assert.equal(f.actions.at(-1).action,'read');
  f.update({autofocus:false});assert.equal(f.nodes.get('#empty').hidden,false);assert.equal(recent.children.length,0);
});

const favoriteCards=[
  {site_key:'one.test',domain:'one.test',title:'Work mail',url:'https://one.test/mail'},
  {site_key:'one.test',domain:'one.test',title:'Docs',url:'https://one.test/docs'},
];
const historyCards=[{site_key:'two.test',domain:'two.test',title:'Two',url:'https://two.test/'}];

test('the cards can show the favorites, which open like a typed address',()=>{
  const f=fixture(new Map([['spark_shortcuts_source','favorites']]));const recent=f.nodes.get('#recent');
  f.update({sites:historyCards,favorites:favoriteCards});
  assert.equal(recent.hidden,false);
  assert.equal(recent.attributes['aria-label'],'Favorites');
  assert.equal(recent.children.length,2);
  assert.equal(recent.children[1].children[1].textContent,'Docs');
  assert.equal(recent.children[1].children[2].textContent,'one.test');
  recent.children[1].listeners.click();
  assert.deepEqual({...f.actions.at(-1)},{action:'navigate',input:'https://one.test/docs'});
  // A refresh keeps the focus on the same favorite, not just on the same site.
  recent.children[1].focus();
  f.update({sites:historyCards,favorites:[favoriteCards[1],favoriteCards[0]]});
  assert.equal(f.document.activeElement,recent.children[0]);
});

test('empty and unreadable favorites have their own messages, whatever the history does',()=>{
  const f=fixture(new Map([['spark_shortcuts_source','favorites']]));
  f.update({sites:null,error:true,favorites:[]});
  assert.equal(f.nodes.get('#error').hidden,true);
  assert.equal(f.nodes.get('#empty').hidden,false);
  assert.equal(f.nodes.get('#empty').textContent,'Your favorites will appear here.');
  f.update({favorites:null});
  assert.equal(f.nodes.get('#error').hidden,false);
  assert.equal(f.nodes.get('#empty').hidden,true);
  assert.equal(f.nodes.get('#error-text').textContent,'Could not load your favorites.');
});

test('the cards can be turned off and the choice applies without a new reply',()=>{
  const f=fixture();const recent=f.nodes.get('#recent');
  f.update({sites:historyCards,favorites:favoriteCards});
  assert.equal(recent.children.length,1);
  f.storage.set('spark_shortcuts_source','off');f.emit('spark-shortcuts-updated');
  assert.equal(recent.hidden,true);
  assert.equal(recent.children.length,0);
  f.update({sites:null,error:true,favorites:null});
  assert.equal(f.nodes.get('#error').hidden,true);
  assert.equal(f.nodes.get('#empty').hidden,true);
  f.storage.set('spark_shortcuts_source','something else');
  f.update({sites:historyCards});
  assert.equal(recent.hidden,false);
  assert.equal(recent.children[0].children[1].textContent,'two.test');
});

for (const transport of ['navigation', 'native message']) test(`new tab bridge rejects delayed replies and captures monotonic actions over ${transport}`,()=>{
  const listeners=new Map(),received=[],sent=[];
  const location={get href(){return 'http://tauri.localhost/new-tab.html';},set href(value){assert.equal(transport,'navigation','native reports must not cancel a page navigation');sent.push(new URL(value));}};
  const window={addEventListener:(type,fn)=>listeners.set(type,fn),dispatchEvent:e=>received.push(e.detail)};window.top=window;
  if (transport === 'native message') window.__sparkPostContent = url => sent.push(new URL(url));
  const document={addEventListener:(type,fn)=>listeners.set(type,fn)};
  const source=readFileSync('src-tauri/src/window/new_tab/bridge.js','utf8').replaceAll('__NEW_TAB_URL__',JSON.stringify(location.href)).replaceAll('__NEW_TAB_TOKEN__',JSON.stringify('artificial-token')).replaceAll('__NEW_TAB_ID__',JSON.stringify('tab-1'));
  runInNewContext(source,{window,document,location,URLSearchParams,crypto:{randomUUID:()=> 'test-document'},CustomEvent:class{constructor(type,init){this.type=type;this.detail=init.detail;}}});
  listeners.get('DOMContentLoaded')();window.__sparkRefreshNewTab();
  window.__sparkNewTabReply('test-document',1,{old:true});window.__sparkNewTabReply('old-document',2,{old:true});assert.equal(received.length,0);
  window.__sparkNewTabReply('test-document',2,{current:true});assert.equal(received.length,1);
  listeners.get('spark-new-tab-action')({detail:{action:'visit',input:'https://one.test/a?q=a&b',site_key:'one.test'}});
  assert.deepEqual(sent.map(url=>url.searchParams.get('sequence')),['1','2','3']);
  assert.equal(sent.at(-1).searchParams.get('input'),'https://one.test/a?q=a&b');assert.equal(sent.at(-1).pathname,'/visit');
  listeners.get('pageshow')({persisted:true});
  assert.equal(sent.at(-1).pathname,'/read');
  assert.equal(sent.at(-1).searchParams.get('request'),'3');
  window.__sparkNewTabReply('test-document',2,{old:true});assert.equal(received.length,1);
});

test('a refresh racing the first reply keeps its request to focus the search',()=>{
  const listeners=new Map(),received=[];
  const location={get href(){return 'http://tauri.localhost/new-tab.html';},set href(value){}};
  const window={addEventListener:(type,fn)=>listeners.set(type,fn),dispatchEvent:e=>received.push(e.detail)};window.top=window;
  const document={addEventListener:(type,fn)=>listeners.set(type,fn)};
  const source=readFileSync('src-tauri/src/window/new_tab/bridge.js','utf8').replaceAll('__NEW_TAB_URL__',JSON.stringify(location.href)).replaceAll('__NEW_TAB_TOKEN__',JSON.stringify('artificial-token')).replaceAll('__NEW_TAB_ID__',JSON.stringify('tab-1'));
  runInNewContext(source,{window,document,location,URLSearchParams,crypto:{randomUUID:()=> 'focus-document'},CustomEvent:class{constructor(type,init){this.type=type;this.detail=init.detail;}}});
  listeners.get('DOMContentLoaded')();window.__sparkRefreshNewTab();
  // The first reply (with focus) arrives after the refresh was sent, so the page drops it.
  window.__sparkNewTabReply('focus-document',1,{autofocus:true});
  window.__sparkNewTabReply('other-document',2,{autofocus:false});
  assert.equal(received.length,0);
  window.__sparkNewTabReply('focus-document',2,{autofocus:false});
  assert.equal(received.length,1);assert.equal(received[0].autofocus,true,'the dropped reply asked for focus');
  // Only once: a later refresh does not take the focus back to the search.
  window.__sparkRefreshNewTab();window.__sparkNewTabReply('focus-document',3,{autofocus:false});
  assert.equal(received[1].autofocus,false);
});

test('widget replies reject old documents, old operations and snapshots predating disconnect',()=>{
  const listeners=new Map(),received=[],sent=[];
  const location={get href(){return 'http://tauri.localhost/new-tab.html';},set href(value){sent.push(new URL(value));}};
  const window={addEventListener:(type,fn)=>listeners.set(type,fn),dispatchEvent:e=>received.push(e.detail)};window.top=window;
  const document={addEventListener:(type,fn)=>listeners.set(type,fn)};
  const source=readFileSync('src-tauri/src/window/new_tab/bridge.js','utf8').replaceAll('__NEW_TAB_URL__',JSON.stringify(location.href)).replaceAll('__NEW_TAB_TOKEN__',JSON.stringify('artificial-token')).replaceAll('__NEW_TAB_ID__',JSON.stringify('tab-1'));
  runInNewContext(source,{window,document,location,URLSearchParams,crypto:{randomUUID:()=> 'current-document'},CustomEvent:class{constructor(type,init){this.type=type;this.detail=init.detail;}}});
  window.__sparkRefreshWidgets();window.__sparkRefreshWidgets();
  window.__sparkWidgetsReply('current-document',1,{version:1});window.__sparkWidgetsReply('old-document',2,{version:2});assert.equal(received.length,0);
  window.__sparkWidgetsReply('current-document',2,{version:3,connected:true});assert.equal(received.length,1);
  listeners.get('spark-new-tab-action')({detail:{action:'widgets',operation:'disconnect',data:{}}});
  window.__sparkWidgetsReply('current-document',3,{version:5,connected:false});
  window.__sparkWidgetsReply('current-document',2,{version:4,connected:true});
  assert.equal(received.length,2);assert.equal(received.at(-1).connected,false);
  assert.equal(sent.at(-1).pathname,'/widgets');assert.equal(sent.at(-1).searchParams.get('operation'),'disconnect');
});

test('a private window says so on the new tab page and a normal one stays quiet',()=>{
  const f=fixture();const notice=f.nodes.get('#private-notice');
  f.update({});
  assert.equal(notice.hidden,true);
  f.update({private:true});
  assert.equal(notice.hidden,false);
  assert.equal(f.nodes.get('#private-title').textContent,JSON.parse(readFileSync('src/lib/i18n/catalogs/en/newtab.json','utf8'))['newtab.private_title']);
  assert.ok(f.nodes.get('#private-body').textContent.length>40);
  f.update({private:false});
  assert.equal(notice.hidden,true,'switching back hides the notice');
});

test('both languages describe the private window without overpromising',()=>{
  for(const language of ['en','pt-BR']){
    const labels=JSON.parse(readFileSync(`src/lib/i18n/catalogs/${language}/newtab.json`,'utf8'));
    assert.ok(labels['newtab.private_title'] && labels['newtab.private_body'],language);
    // Visible to anyone watching: the honest limits are part of the text, not only the docs.
    assert.match(labels['newtab.private_body'],language==='en'?/internet provider/:/provedor de internet/,language);
  }
});
