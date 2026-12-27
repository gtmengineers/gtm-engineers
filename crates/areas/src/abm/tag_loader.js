(function(w,d,C){
if(w.__gtme)return;w.__gtme=1;
var n=w.navigator||{},ua=n.userAgent||"",L=w.location,ss,consent=null,started=0,sent={},H="gtme-hide";
try{ss=w.sessionStorage}catch(e){}
var bot=!!n.webdriver||!ua||/bot|crawl|spider|slurp|headless|lighthouse|pagespeed|preview|facebookexternalhit|phantom|puppeteer|playwright|selenium/i.test(ua);
function g(k){try{return ss?ss.getItem(k):null}catch(e){return null}}
function s(k,v){try{if(ss){v==null?ss.removeItem(k):ss.setItem(k,v)}}catch(e){}}
function E(x){return encodeURIComponent(x)}
function show(){var e=d.getElementById(H);if(e&&e.parentNode)e.parentNode.removeChild(e)}
function cmd(a){if(!a||a[0]!=="consent")return;if(a[1]){consent=1;go()}else{consent=0;s("gtme_a",null);s("gtme_s",null);show()}}
var q=w.gtmeq||[];w.gtme=function(){cmd([].slice.call(arguments))};
for(var i=0;i<q.length;i++)cmd(q[i]);w.gtmeq={push:cmd};
var P=null;try{P=new URL(L.href).searchParams}catch(e){}
var tok=P&&P.get("a");if(tok&&!/^[\w-]{6,40}\.[\w-]{6,40}$/.test(tok))tok=null;
var ed=P&&P.get("gtme_edit");if(ed&&/^[\w-]{10,300}\.[\w-]{10,40}$/.test(ed)){var es=d.createElement("script");es.src=C.o+"/api/abm/tag/editor?t="+encodeURIComponent(ed);(d.head||d.documentElement).appendChild(es);return}
function ready(f){d.readyState==="loading"?d.addEventListener("DOMContentLoaded",f):f()}
function each(k,f){var l=d.querySelectorAll('[data-gtme-slot="'+k+'"]');for(var i=0;i<l.length;i++)f(l[i])}
function el(t,c,x){var e=d.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e}
function safe(h){return typeof h==="string"&&/^(https?:\/\/|\/(?!\/)|#)/i.test(h)?h:null}
function apply(o){
if(o.h1)each("h1",function(e){e.textContent=o.h1});
if(o.sub)each("sub",function(e){e.textContent=o.sub});
if(o.logos&&o.logos.length)each("logos",function(e){e.textContent="";for(var i=0;i<o.logos.length;i++){var l=o.logos[i],x;if(safe(l.src)){x=el("img","gtme-logo");x.src=l.src;x.alt=l.name||""}else x=el("span","gtme-logo",l.name||"");e.appendChild(x)}});
if(o["case"])each("case",function(e){var c=o["case"],h=safe(c.link);e.textContent="";if(c.title)e.appendChild(el("strong","gtme-case-title",c.title));if(c.quote)e.appendChild(el("blockquote","gtme-case-quote",c.quote));if(h){var a=el("a","gtme-case-link",c.linkText||"Read the story");a.href=h;e.appendChild(a)}});
if(o.cta)each("cta",function(e){if(o.cta.text)e.textContent=o.cta.text;var h=safe(o.cta.href);if(h&&e.tagName==="A")e.setAttribute("href",h)})}
function pm(){var m=C.m||[],p=L.pathname.replace(/\/+$/,"");for(var i=0;i<m.length;i++)if(m[i].p.replace(/\/+$/,"")===p)return m[i];return null}
function am(ms,pg){var miss=[];for(var i=0;i<ms.length;i++){var m=ms[i],e=null;try{e=d.querySelector(m.s)}catch(x){}
var t=e?(e.textContent||"").replace(/\s+/g," ").trim():"";
if(!e||(m.f&&(m.k==="text"||m.k==="link")&&t.indexOf(m.f)!==0)){miss.push(m.i);continue}
if(m.k==="text")e.textContent=m.v;else if(m.k==="link"){var h=safe(m.v);if(h)e.setAttribute("href",h)}
else if(m.k==="image"){if(/^https:\/\//.test(m.v)&&e.tagName==="IMG"){e.removeAttribute("srcset");e.src=m.v}}
else if(m.k==="block"){if(m.v==="hide")e.style.display="none"}}
if(miss.length&&pg)try{w.fetch(C.o+"/api/abm/p/miss",{method:"POST",body:JSON.stringify({k:C.k,pg:pg,ids:miss}),keepalive:true,credentials:"omit",headers:{"content-type":"text/plain"}}).catch(function(){})}catch(x){}}
function beat(v){
if(bot||consent===0)return;var p=L.pathname;if(sent[p])return;sent[p]=1;
var sid=g("gtme_s");if(!sid){sid=Math.random().toString(36).slice(2,12);s("gtme_s",sid)}
var u={},r="";if(P){var k=["source","medium","campaign","term","content"];for(var i=0;i<5;i++){var x=P.get("utm_"+k[i]);if(x)u[k[i]]=x.slice(0,100)}}
try{r=d.referrer?new URL(d.referrer).hostname:""}catch(e){}
var b=JSON.stringify({k:C.k,j:1,p:p.slice(0,300),u:(L.origin+p).slice(0,500),r:r,a:tok||undefined,s:sid,c:consent,x:w.innerWidth||0,v:v||undefined,m:u});
var url=C.o+"/api/abm/collect";
try{if(w.fetch){w.fetch(url,{method:"POST",body:b,keepalive:true,credentials:"omit",headers:{"content-type":"text/plain"}}).catch(function(){});return}}catch(e){}
try{n.sendBeacon&&n.sendBeacon(url,b)}catch(e){}}
function run(){
var mk=pm();
if(!C.p||(!tok&&!(mk&&mk.i))||bot||!w.fetch){beat("");return}
var st=d.createElement("style");st.id=H;var css="[data-gtme-slot]{visibility:hidden!important}";if(mk)for(var z=0;z<mk.s.length;z++)css+="\n"+mk.s[z]+"{visibility:hidden!important}";st.textContent=css;(d.head||d.documentElement).appendChild(st);
var late=0,t=setTimeout(function(){late=1;show();beat("")},C.t||400);
w.fetch(C.o+"/api/abm/p?k="+E(C.k)+"&a="+E(tok||"")+"&path="+E(L.pathname),{credentials:"omit"}).then(function(r){return r.ok?r.json():null}).then(function(j){
if(late)return;clearTimeout(t);ready(function(){var v="";try{if(j&&j.swaps){apply(j.swaps);v=j.v||""}}catch(e){}try{if(j&&j.marks&&j.marks.length){am(j.marks,j.pg);v=v||j.pg||""}}catch(e){}show();beat(v)})
},function(){if(late)return;clearTimeout(t);show();beat("")})}
function go(){if(started||consent===0||(C.w&&consent!==1))return;started=1;
if(tok)s("gtme_a",tok);else tok=g("gtme_a");
run();
var h=w.history;if(h&&h.pushState){var ps=h.pushState;h.pushState=function(){var r=ps.apply(this,arguments);setTimeout(run,0);return r};w.addEventListener("popstate",function(){setTimeout(run,0)})}}
go();
})(window,document,__CFG__);