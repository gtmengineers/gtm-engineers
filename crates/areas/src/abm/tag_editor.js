(function(w,d,C){
if(w.__gtmeEd)return;w.__gtmeEd=1;
function E(x){return encodeURIComponent(x)}
function el(t,css,x){var e=d.createElement(t);if(css)e.style.cssText=css;if(x!=null)e.textContent=x;return e}
function api(m,body,cb){var o={method:m,credentials:"omit"};if(body){o.body=JSON.stringify(body);o.headers={"content-type":"text/plain"}}
w.fetch(C.o+"/api/abm/tag/marks?t="+E(C.t)+(m==="DELETE"&&body?"&id="+E(body.id):""),o).then(function(r){return r.json().then(function(j){return{ok:r.ok,j:j}})}).then(function(x){cb(x.ok?null:(x.j&&x.j.error)||"That didn't work",x.j)},function(){cb("Couldn't reach GTM Engineers",null)})}
var Z="2147483646",F="font:13px/1.4 -apple-system,system-ui,sans-serif;color:#18181b;";
var box=el("div","position:fixed;pointer-events:none;z-index:"+Z+";border:2px solid #3d4ee6;border-radius:4px;background:rgba(61,78,230,.08);transition:all .05s;display:none");
var pn=el("div","position:fixed;right:16px;bottom:16px;width:320px;max-height:70vh;overflow:auto;z-index:"+Z+";background:#fff;border-radius:12px;box-shadow:0 0 0 1px #e3e3e8,0 20px 40px -12px rgba(0,0,0,.3);padding:14px;"+F);
d.body.appendChild(box);d.body.appendChild(pn);
var marks=[],pick=null,name="";
function cssEsc(s){return w.CSS&&w.CSS.escape?w.CSS.escape(s):s.replace(/[^a-zA-Z0-9_-]/g,"\\$&")}
function selOf(e){
if(e.id&&!/\d{4,}/.test(e.id)&&d.querySelectorAll("#"+cssEsc(e.id)).length===1)return"#"+cssEsc(e.id);
var parts=[];for(var x=e;x&&x.nodeType===1&&x!==d.body;x=x.parentElement){
if(x!==e&&x.id&&!/\d{4,}/.test(x.id)){parts.unshift("#"+cssEsc(x.id));break}
var t=x.tagName.toLowerCase(),i=1,s=x.previousElementSibling;for(;s;s=s.previousElementSibling)if(s.tagName===x.tagName)i++;
var n=0,c=x.parentElement?x.parentElement.children:[];for(var k=0;k<c.length;k++)if(c[k].tagName===x.tagName)n++;
parts.unshift(n>1?t+":nth-of-type("+i+")":t)}
return parts.join(" > ")}
function txt(e){return(e.textContent||"").replace(/\s+/g," ").trim()}
function kindOf(e){var t=e.tagName;if(t==="IMG"||t==="PICTURE")return"image";if(t==="A")return"link";var s=txt(e);return s&&e.children.length<=2&&s.length<=300?"text":"block"}
function mine(e){return e===pn||pn.contains(e)||e===box}
function at(e){if(!e||mine(e)){box.style.display="none";return}var r=e.getBoundingClientRect();box.style.display="block";box.style.left=r.left-2+"px";box.style.top=r.top-2+"px";box.style.width=r.width+4+"px";box.style.height=r.height+4+"px"}
d.addEventListener("mouseover",function(ev){if(!pick)at(ev.target)},true);
d.addEventListener("click",function(ev){if(mine(ev.target))return;ev.preventDefault();ev.stopPropagation();pick=ev.target;at(pick);name=kindOf(pick)==="text"?txt(pick).slice(0,40):"";draw()},true);
function btn(x,css,f){var b=el("button","cursor:pointer;border:0;border-radius:8px;padding:7px 12px;"+F+(css||"background:#f1f1f3"),x);b.onclick=function(ev){ev.preventDefault();ev.stopPropagation();f()};return b}
function draw(){pn.textContent="";
pn.appendChild(el("div","font-weight:600;font-size:14px;margin-bottom:4px","Mark parts that change per company"));
if(!pick){pn.appendChild(el("div","color:#52525b;margin-bottom:10px","Click any text, picture, link or section on this page."))}
else{var k=kindOf(pick),f=el("div","display:flex;flex-direction:column;gap:8px;padding:10px;border-radius:8px;background:#eff1fe;margin:8px 0");
f.appendChild(el("div","color:#52525b",k==="text"?"“"+txt(pick).slice(0,80)+"”":k==="image"?"A picture":k==="link"?"A link: “"+txt(pick).slice(0,40)+"”":"A section"));
var inp=el("input","padding:7px 9px;border:1px solid #d1d1d8;border-radius:7px;"+F);inp.placeholder="Name it, e.g. Headline";inp.value=name;inp.oninput=function(){name=inp.value};f.appendChild(inp);
var sel=el("select","padding:7px 9px;border:1px solid #d1d1d8;border-radius:7px;"+F);var ks=[["text","Text"],["image","Picture"],["link","Link"],["block","Section (show or hide)"]];
for(var i=0;i<ks.length;i++){var o=el("option",null,ks[i][1]);o.value=ks[i][0];if(ks[i][0]===k)o.selected=true;sel.appendChild(o)}f.appendChild(sel);
var row=el("div","display:flex;gap:6px");row.appendChild(btn("Mark it","background:#3d4ee6;color:#fff",function(){
var p=pick;api("POST",{sel:selOf(p),fp:sel.value==="image"?(p.getAttribute("alt")||""):txt(p).slice(0,80),kind:sel.value,label:name},function(err,j){if(err){msg=err}else{marks=j.marks||[];pick=null;msg=""}box.style.display="none";draw()})}));
row.appendChild(btn("Cancel",null,function(){pick=null;box.style.display="none";draw()}));f.appendChild(row);pn.appendChild(f)}
if(msg)pn.appendChild(el("div","color:#c42b22;margin:6px 0",msg));
pn.appendChild(el("div","font-weight:600;margin:10px 0 4px",marks.length?"Marked ("+marks.length+")":"Nothing marked yet"));
for(var j=0;j<marks.length;j++)(function(m){var r=el("div","display:flex;gap:8px;align-items:center;padding:5px 0;border-top:1px solid #f1f1f3");
r.appendChild(el("span","flex:1",m.label));r.appendChild(el("span","color:#71717a;font-size:12px",m.kind));
r.appendChild(btn("×","background:transparent;padding:2px 6px",function(){api("DELETE",{id:m.id},function(err,j2){if(!err)marks=j2.marks||[];draw()})}));
r.onmouseenter=function(){try{at(d.querySelector(m.s||m.sel))}catch(e){}};pn.appendChild(r)})(marks[j]);
var done=el("div","display:flex;gap:6px;margin-top:12px");done.appendChild(btn("Done","background:#18181b;color:#fff",function(){var u=new URL(w.location.href);u.searchParams.delete("gtme_edit");w.location.href=u.href}));
done.appendChild(el("span","color:#71717a;font-size:12px;align-self:center","Back in GTM Engineers, set how each part changes."));pn.appendChild(done)}
var msg="";
api("GET",null,function(err,j){if(err)msg=err;else marks=(j&&j.marks)||[];draw()});
draw();
})(window,document,__CFG__);