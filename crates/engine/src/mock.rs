//! Registry mock answers (no transport, credentials or environment reads).
use crate::{
    OpResult, Result,
    registry::{Operation, h},
    text,
};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
pub(super) const FIRST: [&str; 12] = [
    "Paige", "Marcus", "Dana", "Hannah", "Ivy", "Leo", "Sam", "Ana", "Noah", "Maya", "Ryan",
    "Elena",
];
pub(super) const LAST: [&str; 12] = [
    "Shah", "Turner", "Kim", "Lopez", "Morgan", "Patel", "Reyes", "Dubois", "Brennan", "Clarke",
    "Okafor", "Varga",
];
pub(super) const PLACE: [&str; 12] = [
    "Smile", "Bright", "Cedar", "Harbor", "Summit", "Maple", "Union", "River", "Oak", "Pine",
    "Elm", "Lake",
];
pub(super) const SECTOR: [&str; 7] = [
    "Legal",
    "Dental",
    "Advisory",
    "Staffing",
    "Software",
    "Engineering",
    "Health",
];
pub(super) fn slug(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}
pub(super) fn title(s: &str) -> String {
    regex::Regex::new(r"\b\w")
        .expect("constant regex")
        .replace_all(s, |c: &regex::Captures<'_>| c[0].to_uppercase())
        .into_owned()
}
fn hit(d: Value, cost: f64, p: &str) -> OpResult {
    OpResult::new("hit", Some(d), cost, p)
}
fn miss(cost: f64, p: &str) -> OpResult {
    OpResult::new("miss", None, cost, p)
}
fn titles(i: &Value, default: &[&str]) -> Vec<String> {
    i["titles"]
        .as_array()
        .filter(|a| !a.is_empty())
        .map_or_else(
            || default.iter().map(|s| (*s).into()).collect(),
            |a| a.iter().map(text).collect(),
        )
}
pub fn operation(op: &Operation, i: &Value, now: DateTime<Utc>) -> Result<OpResult> {
    let dom = text(&i["domain"]);
    let q = text(&i["q"]);
    let exclude = text(&i["exclude"]);
    let limit = |n: u64| i["limit"].as_u64().unwrap_or(n).min(100) as usize;
    Ok(match op.id.as_str(){
        "wf.find"=>return crate::waterfall::mock_find(i),
        "wf.check"=>crate::waterfall::mock_check(i),
        "tech.stack"=>hit(json!(["Shopify","Klaviyo","Meta Pixel"][..1+h(&dom)as usize%3].to_vec()),0.04,"mock-tech"),
        "people.at_company"=>{
            let x=h(&format!("people{dom}"));if x.is_multiple_of(11){miss(0.,"mock-people")}else{
                let ts=titles(i,&["Head of Operations","COO","Head of Growth"]);let n=limit(3).min(1+x as usize%5).max(1);
                hit(json!((0..n).map(|k|{let y=h(&format!("{dom}|{k}"))as usize;let f=FIRST[y%12];let l=LAST[(y>>5)%12];json!({"name":format!("{f} {l}"),"first_name":f,"title":gtm_core::job_title::job_title(&ts[(x as usize+k)%ts.len()]),"linkedin_url":format!("https://www.linkedin.com/in/{}-{}-{}",f.to_lowercase(),l.to_lowercase(),y%900+100)})}).collect::<Vec<_>>()),0.001*n as f64,"mock-people")
            }
        }
        "people.find"=>{
            let x=h(&format!("pf{q}{exclude}"));let at=if dom.is_empty(){None}else{Some(h(&format!("pfd{dom}{q}"))as usize%24)};let count=at.map_or(800+x as usize%7200,|n|if n%7==0{0}else{n});
            if i["count_only"]==true{hit(json!({"count":count}),0.,"mock-search-a")}else{
                let n=limit(25).min(at.map_or(100,|_|count));if n==0{miss(0.,"mock-search-a")}else{
                    let role=regex::Regex::new(r"(?i)(head of [a-z]+|coo|ceo|cfo|vp [a-z]+|director of [a-z]+|founder)").expect("constant regex").find(&q).map(|m|gtm_core::job_title::job_title(m.as_str()));
                    let rows=(0..n).map(|k|{let y=h(&format!("{q}|{exclude}|{k}{}",if dom.is_empty(){String::new()}else{format!("|{dom}")}))as usize;let f=FIRST[y%12];let l=LAST[(y>>4)%12];let co=format!("{} {}",PLACE[(y>>7)%12],SECTOR[(y>>9)%7]);json!({"full_name":format!("{f} {l}"),"first_name":f,"title":role.clone().unwrap_or_else(||["Head of Operations","COO","VP Operations"][y%3].into()),"linkedin":format!("https://www.linkedin.com/in/{}-{}-{}",f.to_lowercase(),l.to_lowercase(),y%1000000),"company":co,"domain":if dom.is_empty(){format!("{}.com",slug(&co))}else{dom.clone()},"location":(["Austin, TX","Boston, MA","Chicago, IL","Denver, CO","Atlanta, GA","Seattle, WA"][y%6])})}).collect::<Vec<_>>();
                    hit(json!({"rows":rows,"count":count}),0.001*n as f64,if exclude.is_empty(){"mock-search-a"}else{"mock-search-b"})
                }
            }
        }
        "companies.find"=>{
            let count=150+h(&format!("cf{q}{exclude}"))%2850;let p=if exclude.is_empty(){"mock-search-a"}else{"mock-search-b"};
            if i["count_only"]==true{hit(json!({"count":count}),0.,"mock-search-a")}else{let rows=(0..limit(25)).map(|k|{let y=h(&format!("{q}|{exclude}|c{}",k+i["offset"].as_u64().unwrap_or(0)as usize))as usize;let co=format!("{} {} {}",PLACE[y%12],SECTOR[(y>>5)%7],["Group","Partners","Co","Labs"][(y>>9)%4]);json!({"company":co,"domain":format!("{}.com",slug(&co)),"industry":format!("{} services",SECTOR[(y>>5)%7]),"employees":10+y%490,"country":(["US","US","GB","CA"][y%4])})}).collect::<Vec<_>>();hit(json!({"rows":rows,"count":count}),0.,p)}
        }
        "maps.search"=>{
            let re=regex::Regex::new(r"(?i)\s+in\s+").expect("constant regex");let parts=re.split(&q).collect::<Vec<_>>();let kind=parts.first().copied().filter(|s|!s.trim().is_empty()).unwrap_or("business").trim();let city=parts.get(1).copied().filter(|s|!s.trim().is_empty()).unwrap_or("Austin").trim();let word=title(kind.trim_end_matches('s'));
            hit(json!((0..limit(20).min(20)).map(|k|{let nm=format!("{} {word} {}",PLACE[(h(&format!("{kind}{city}"))as usize+k)%12],if k<12{String::new()}else{k.to_string()}).trim().to_owned();json!({"company":nm,"domain":format!("{}.com",slug(&nm)),"phone":format!("+1 512 555 {}",1000+k),"address":format!("{} Main St, {city}",100+k*7),"rating":format!("{:.1}",3.8+f64::from(h(&nm)%12)/10.),"reviews":20+h(&nm)%400,"category":word})}).collect::<Vec<_>>()),0.00015,"mock-maps")
        }
        "companies.hiring"=>{let role=i["role"].as_str().unwrap_or("Operations Manager");let n=limit(20).min(20);hit(json!((0..n).map(|k|{let nm=format!("{} {}",PLACE[(h(role)as usize+k*3)%12],["Labs","Group","Partners","Systems","Works"][k%5]);json!({"company":nm,"domain":format!("{}.com",slug(&nm)),"hiring_for":role,"posted":(now-Duration::days(k as i64%14)).format("%Y-%m-%d").to_string()})}).collect::<Vec<_>>()),0.000495*n as f64,"mock-jobs")}
        "crm.list"=>hit(json!((0..limit(15).min(15)).map(|k|{let f=FIRST[k%12];let co=format!("{} {}",PLACE[k%12],["Legal","Dental","Advisory"][k%3]);let domain=format!("{}.com",slug(&co));json!({"full_name":format!("{f} {}",LAST[(k*5)%12]),"email":format!("{}@{domain}",f.to_lowercase()),"company":co,"domain":domain,"title":(["COO","Head of Operations","Office Manager"][k%3])})}).collect::<Vec<_>>()),0.,i["app"].as_str().unwrap_or("")),
        "person.profile"=>{let li=text(&i["linkedin_url"]);let handle=li.trim_end_matches('/').split('/').next_back().unwrap_or("person");hit(json!({"full_name":handle.split('-').map(title).collect::<Vec<_>>().join(" "),"headline":"Head of Operations","location":"United States","followers":800,"about":"Demo profile"}),0.002,"mock-profile")}
        "company.headcount"=>{let x=dom.encode_utf16().map(u32::from).sum::<u32>();let n=40+x%400;hit(json!({"employees":n,"range":if n<200{"51-200"}else{"201-500"},"growth_6m":i64::from(x%30)-5,"growth_12m":i64::from(x%50)-5,"sales":(f64::from(n)*0.18+0.5).floor()as i64,"engineering":(f64::from(n)*0.35+0.5).floor()as i64,"marketing":(f64::from(n)*0.08+0.5).floor()as i64,"as_of":now.format("%Y-%m-%d").to_string()}),0.049,"companyenrich")}
        "domain.traffic"=>{let x=dom.encode_utf16().map(u32::from).sum::<u32>();hit(json!({"organic_clicks":800+(x%90)*110,"paid_clicks":if x.is_multiple_of(3){120+(x%40)*9}else{0},"keywords":120+(x%70)*13,"ad_budget":if x.is_multiple_of(3){400+(x%20)*75}else{0},"month":now.format("%Y-%m").to_string()}),0.001,"spyfu")}
        "web.scrape"=>{let url=text(&i["url"]);let url=if url.starts_with("http://")||url.starts_with("https://"){url}else{format!("https://{url}")};let host=url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").split('/').next().unwrap_or("");hit(json!({"title":format!("{host} · home"),"text":format!("Welcome to {host}. We help teams do their best work, with plans for every size of company."),"url":url}),0.003,"treg")}
        "domain.emails"=>{let people=[("Ana Ruiz","Head of Sales"),("Ben Ito","Marketing Lead"),("Cara Holt","Founder")].iter().map(|(n,t)|json!({"email":format!("{}@{dom}",n.split(' ').next().unwrap_or("").to_lowercase()),"name":n,"title":t})).collect::<Vec<_>>();hit(json!({"count":3,"pattern":"{first}","emails":people.iter().map(|p|text(&p["email"])).collect::<Vec<_>>().join(", "),"people":people}),0.01,"tomba")}
        "company.jobs"=>{let jobs=["Account Executive","Growth Marketer","Senior Engineer"].iter().enumerate().map(|(k,t)|json!({"title":t,"posted":(now-Duration::days(k as i64*6)).format("%Y-%m-%d").to_string(),"location":"Remote","url":""})).collect::<Vec<_>>();hit(json!({"count":3,"titles":"Account Executive, Growth Marketer, Senior Engineer","latest":"Account Executive","posted":jobs[0]["posted"],"url":"","jobs":jobs}),0.01,"treg")}
        "web.people"=>{let d=dom.to_lowercase();let x=h(&format!("site{d}"))as usize;if d.is_empty()||x.is_multiple_of(6){miss(0.01,"mock-extract")}else{let f=FIRST[x%12];let ts=titles(i,&["Owner"]);let name=format!("{f} {}",LAST[(x>>5)%12]);let t=gtm_core::job_title::job_title(&ts[(x>>3)%ts.len()]);hit(json!({"name":name,"first_name":f,"title":t,"email":if x.is_multiple_of(4){json!(format!("{}@{d}",f.to_lowercase()))}else{Value::Null},"generic_email":if x.is_multiple_of(3){json!(format!("hello@{d}"))}else{Value::Null},"people":[{"name":name,"title":t},{"name":format!("{} {}",FIRST[(x>>7)%12],LAST[(x>>11)%12]),"title":"Office Manager"}],"source_url":format!("https://{d}/about")}),0.02,"mock-extract")}}
        "email.guess"=>guess(i),
        "instagram.search"=>hit(json!(["studio","collective","co","lab","house"].iter().enumerate().map(|(k,w)|{let handle=format!("{}{w}",slug(&q));json!({"name":title(&format!("{q} {w}")),"handle":handle,"profile_url":format!("https://www.instagram.com/{handle}/"),"bio":format!("{q} · demo account"),"followers":1200*(k+1)})}).collect::<Vec<_>>()),0.002,"mock-instagram"),
        _=>return crate::mock_more::operation(op,i,now),
    })
}
fn guess(i: &Value) -> OpResult {
    let shape = text(&i["shape"]);
    let dom = text(&i["domain"])
        .trim()
        .to_lowercase()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or("")
        .to_owned();
    let provider = if shape == "given" {
        "site-email"
    } else if shape == "generic" {
        "generic-inbox"
    } else {
        "name-pattern"
    };
    let email = if shape == "given" || shape == "generic" {
        let e = text(&i["email"]).trim().to_lowercase();
        if e.ends_with(&format!("@{dom}")) {
            Some(e)
        } else if shape == "generic" {
            Some(format!("info@{dom}"))
        } else {
            None
        }
    } else {
        let name = text(&i["full_name"]).to_lowercase();
        let re =
            regex::Regex::new(r"\b(dr|mr|mrs|ms|dds|dmd|md|jr|sr|phd)\b").expect("constant regex");
        let name = name
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_whitespace() || *c == '-')
            .collect::<String>();
        let name = re.replace_all(&name, "");
        let parts = name.split_whitespace().collect::<Vec<_>>();
        if parts.len() < 2 {
            None
        } else {
            let f = parts[0].replace('-', "");
            let l = parts[parts.len() - 1].replace('-', "");
            let local = match shape.as_str() {
                "first.last" => format!("{f}.{l}"),
                "first" => f.clone(),
                "flast" => format!("{}{l}", f.chars().next().unwrap_or(' ')),
                _ => format!("{f}{l}"),
            };
            Some(format!("{local}@{dom}"))
        }
    };
    let Some(email) = email.filter(|e| {
        regex::Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$")
            .expect("constant regex")
            .is_match(e)
    }) else {
        return miss(0., provider);
    };
    if h(&format!(
        "mx{}",
        email.split('@').nth(1).unwrap_or("").to_lowercase()
    ))
    .is_multiple_of(17)
    {
        let mut r = miss(0., provider);
        r.message = Some("The domain takes no mail".into());
        return r;
    }
    hit(
        json!({"email":email,"shape":shape,"built":shape!="given","generic":shape=="generic","no_greeting":shape=="generic","checks":["syntax","mail server"]}),
        0.,
        provider,
    )
}
