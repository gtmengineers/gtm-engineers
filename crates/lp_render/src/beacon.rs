//! The hosted page's inline beacon (Node `lib/lp-beacon.ts`): ONE view event on load, ONE depth event when the page is
//! hidden. `b`: `{url, pageId, versionId, holdout?, wouldBe?, account?}`.

use crate::render::helpers::{js_str, json_str, truthy};
use serde_json::Value;

/// Links that book a meeting (the JavaScript regex, as the page carries it).
pub const BOOKING_LINK: &str = r"/calendly\.com|(^|\/\/|\.)cal\.com|meetings\.hubspot\.com|hubspot\.com\/meetings|savvycal\.com|chilipiper\.com|zcal\.co|tidycal\.com|#book$/i";
/// The same test in Rust.
pub fn is_booking_link(href: &str) -> bool {
    use std::sync::LazyLock;
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)calendly\.com|(^|//|\.)cal\.com|meetings\.hubspot\.com|hubspot\.com/meetings|savvycal\.com|chilipiper\.com|zcal\.co|tidycal\.com|#book$").expect("re")
    });
    RE.is_match(href)
}

pub fn beacon_script(b: &Value) -> String {
    let j = |v: &Value| {
        if v.is_null() {
            "undefined".to_string()
        } else if v.is_string() {
            json_str(&js_str(v))
        } else {
            serde_json::to_string(v).unwrap_or_default()
        }
    };
    let acc = if truthy(&b["account"]) {
        format!(",a:{}", j(&b["account"]))
    } else {
        String::new()
    };
    let base = format!("p:{},v:{}{acc},id:id", j(&b["pageId"]), j(&b["versionId"]));
    let mut s = String::new();
    s.push_str(r#"<script>(function(){try{var m=document.cookie.match(/(?:^|; )lpvid=([^;]+)/),id=m?m[1]:Math.random().toString(36).slice(2)+Date.now().toString(36);if(!m)document.cookie="lpvid="+id+";path=/;max-age=31536000;samesite=lax";"#);
    s.push_str(&format!(r#"var U={},S=function(o){{var d=JSON.stringify(o);navigator.sendBeacon?navigator.sendBeacon(U,d):fetch(U,{{method:"POST",body:d,keepalive:true}})}};"#, j(&b["url"])));
    let w = if truthy(&b["wouldBe"]) {
        format!(",w:{}", j(&b["wouldBe"]))
    } else {
        String::new()
    };
    s.push_str(&format!(
        "S({{p:{},v:{},h:{}{w}{acc},id:id,r:document.referrer.slice(0,200)}});",
        j(&b["pageId"]),
        j(&b["versionId"]),
        if truthy(&b["holdout"]) { 1 } else { 0 }
    ));
    s.push_str(r#"var E=[].slice.call(document.querySelectorAll("[data-sid]")),seen={},o=[],far=-1,bk=0,done=0;"#);
    s.push_str(r#"if("IntersectionObserver"in window){var io=new IntersectionObserver(function(es){es.forEach(function(x){if(!x.isIntersecting)return;var i=E.indexOf(x.target),s=x.target.getAttribute("data-sid");if(!seen[s]){seen[s]=1;o.push(s)}if(i>far)far=i;io.unobserve(x.target)})},{rootMargin:"0px 0px -33% 0px"});E.forEach(function(e){io.observe(e)})}"#);
    s.push_str(&format!(r##"document.addEventListener("click",function(e){{var a=e.target&&e.target.closest?e.target.closest("a"):null;if(a&&({BOOKING_LINK}.test(a.getAttribute("href")||"")||a.closest("#book")))bk=1}},true);"##));
    s.push_str(&format!(r#"var H=function(){{if(done||(!o.length&&!bk))return;done=1;S({{{base},k:"d",s:o.slice(0,40),f:far>=0?E[far].getAttribute("data-sid"):null,b:bk}})}};"#));
    s.push_str(r#"addEventListener("pagehide",H);document.addEventListener("visibilitychange",function(){if(document.visibilityState==="hidden")H()})"#);
    s.push_str("}catch(e){}})()</script>");
    s
}
