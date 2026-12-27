use crate::mock::{PLACE, SECTOR, slug, title};
use crate::{
    OpResult, Result,
    registry::{Operation, h},
    text,
};
use chrono::{DateTime, Datelike, Duration, Utc};
use serde_json::{Value, json};
fn hit(d: Value, c: f64, p: &str) -> OpResult {
    OpResult::new("hit", Some(d), c, p)
}
pub fn operation(op: &Operation, i: &Value, now: DateTime<Utc>) -> Result<OpResult> {
    let q = text(&i["q"]);
    let dom = text(&i["domain"]);
    let limit = i["limit"].as_u64().unwrap_or(10) as usize;
    Ok(match op.id.as_str() {
        "signal.job_change" => {
            let x = h(&format!(
                "job{}{}",
                text(&i["full_name"]),
                text(&i["company"])
            )) as usize;
            let mut d = json!({"changed":x.is_multiple_of(4)});
            if x.is_multiple_of(4) {
                let a = [
                    "Glow", "Salt", "Vela", "Copper", "Pebble", "Tide", "Meadow", "Fern", "Ridge",
                    "Halo", "Lumen", "Juniper", "Clover", "Ember", "Willow", "Nova",
                ];
                let b = [
                    "Labs",
                    "Systems",
                    "Group",
                    "Partners",
                    "Software",
                    "Logistics",
                    "Health",
                    "Capital",
                    "Works",
                    "Studio",
                ];
                let bi = ((x as i32) >> 3) % 10;
                let co = format!(
                    "{} {}",
                    a[x % 16],
                    usize::try_from(bi)
                        .ok()
                        .and_then(|n| b.get(n))
                        .unwrap_or(&"undefined")
                );
                d["new_company"] = json!(co);
                d["new_domain"] = json!(format!("{}.com", slug(&co)));
                d["title"] = json!(
                    [
                        "Head of Operations",
                        "Operations Manager",
                        "Legal Operations Lead",
                        "Contract Manager",
                        "Finance Operations Lead"
                    ][x % 5]
                );
            }
            hit(d, 0.075, "mock-job")
        }
        "web.search" => {
            let topic=regex::Regex::new(r#"(?i)\b(association|member|members|directory|find a|list|of|exhibitors?|near me|providers?|"|')\b"#).expect("constant regex").replace_all(&q," ").split_whitespace().collect::<Vec<_>>().join(" ");
            let topic = if topic.is_empty() { "industry" } else { &topic };
            let word = title(topic);
            let slug = slug(topic);
            let x = h(&q);
            let rows = vec![
                json!({"title":format!("{word} Association: Member Directory"),"url":format!("https://www.{slug}association.org/members"),"snippet":format!("Find a member. Search {} {topic} members by state.",300+x%900)}),
                json!({"title":format!("Find a {word} Provider | {word} Network"),"url":format!("https://find.{slug}network.com/directory"),"snippet":format!("Browse listed {topic} businesses near you.")}),
                json!({"title":format!("{word} Expo {}: Exhibitor List",now.year()),"url":format!("https://{slug}expo.com/exhibitors"),"snippet":format!("{} exhibitors.",80+x%200)}),
                json!({"title":format!("What is {topic}? (Wikipedia)"),"url":format!("https://en.wikipedia.org/wiki/{slug}"),"snippet":"Encyclopedia article."}),
                json!({"title":format!("Top 10 {topic} companies"),"url":format!("https://blog.example.com/top-{slug}"),"snippet":"Our pick of the best."}),
            ];
            hit(
                json!(rows.into_iter().take(limit).collect::<Vec<_>>()),
                0.0009,
                "mock-serp",
            )
        }
        "web.list" => {
            let url = text(&i["url"]);
            let re = regex::Regex::new(r"[?&]page=(\d+)").expect("constant regex");
            let page = re
                .captures(&url)
                .and_then(|c| c[1].parse::<u32>().ok())
                .unwrap_or(1);
            let base = re.replace(&url, "");
            let x = h(&base) as usize;
            if base.trim_end_matches('/').ends_with("/categories") {
                let cats=SECTOR.iter().map(|c|json!({"company":c,"domain":"","city":null,"region":null,"country":null,"phone":null,"category":c,"profile_url":format!("{base}/{}",c.to_lowercase())})).collect::<Vec<_>>();
                let categories = cats
                    .iter()
                    .map(|c| json!({"name":c["company"],"url":c["profile_url"]}))
                    .collect::<Vec<_>>();
                hit(
                    json!({"items":cats,"total":null,"next":null,"index":true,"categories":categories}),
                    0.01,
                    "mock-extract",
                )
            } else {
                let items=(0..12).map(|k|{let y=h(&format!("{base}|{page}|{k}"))as usize;let co=format!("{} {} {}",PLACE[y%12],SECTOR[(x>>3)%7],["Practice","Group","Partners","Studio","Clinic","Co"][(y>>7)%6]);let slug=regex::Regex::new(r"[^a-z0-9]+").expect("constant regex").replace_all(&co.to_lowercase(),"-").into_owned();json!({"company":co,"domain":if y.is_multiple_of(5){String::new()}else{format!("{}.com",crate::mock::slug(&co))},"city":(["Austin","Denver","Tampa","Columbus","Portland","Raleigh","Phoenix","Boston"][(y>>11)%8]),"region":null,"country":"US","phone":null,"category":SECTOR[(x>>3)%7],"profile_url":format!("{base}/{slug}")})}).collect::<Vec<_>>();
                hit(
                    json!({"items":items,"total":36,"next":if page<3{json!(format!("{base}{}page={}",if base.contains('?'){"&"}else{"?"},page+1))}else{Value::Null}}),
                    0.01,
                    "mock-extract",
                )
            }
        }
        "companies.similar" => {
            let base = dom.split('.').next().unwrap_or("");
            let rows=["Labs","Works","Group","Partners","Studio"].iter().map(|w|json!({"company":format!("{} {w}",capitalise(base)),"domain":format!("{base}{}.com",w.to_lowercase()),"employees":120,"industry":"Software","country":"US"})).collect::<Vec<_>>();
            let companies = rows
                .iter()
                .map(|c| text(&c["company"]))
                .collect::<Vec<_>>()
                .join(", ");
            hit(
                json!({"count":rows.len(),"companies":companies,"rows":rows}),
                0.01,
                "mock-similar",
            )
        }
        "social.posts" => social_posts(i, now),
        "social.latest" => {
            let r = social_posts(i, now);
            let posts = r
                .data
                .as_ref()
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let first = posts.first().cloned().unwrap_or(Value::Null);
            hit(
                json!({"latest":first["text"],"posted":text(&first["at"]).chars().take(10).collect::<String>(),"url":first["url"],"posts":posts.len(),"recent":posts.iter().take(5).map(|p|text(&p["text"]).chars().take(160).collect::<String>()).collect::<Vec<_>>().join(" | ")}),
                r.cost_usd,
                r.provider.as_deref().unwrap_or(""),
            )
        }
        "social.engagers" => social_engagers(i),
        "meta_ads.search" => {
            let per = i["per"].as_str().unwrap_or("advertiser");
            let base = i
                .get("q")
                .or_else(|| i.get("page"))
                .and_then(Value::as_str)
                .unwrap_or("Demo");
            let mut rows = vec![];
            for (j, w) in ["Group", "Labs", "Studio", "Partners"].iter().enumerate() {
                for k in 0..if per == "ad" { 2 } else { 1 } {
                    let mut row = json!({"advertiser":format!("{} {w}",capitalise(base)),"page_url":"","ad_text":format!("Demo ad {} about {}",k+1,i["q"].as_str().unwrap_or("it")),"landing":format!("https://example.com/{j}"),"started":"2026-10-01"});
                    if per == "ad" {
                        row["active"] = json!(true);
                        row["ad_url"] =
                            json!(format!("https://www.facebook.com/ads/library/?id={j}{k}"))
                    } else {
                        row["ads"] = json!(2)
                    }
                    rows.push(row)
                }
            }
            if per == "ad" {
                rows.truncate(i["limit"].as_u64().unwrap_or(100) as usize)
            }
            hit(json!(rows), 0.002, "mock-meta-ads")
        }
        _ => return Err(crate::bad(format!("Unknown operation: {}", op.id))),
    })
}
fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| {
        format!("{}{}", f.to_uppercase(), c.as_str())
    })
}
fn social_posts(i: &Value, now: DateTime<Utc>) -> OpResult {
    let account = text(&i["account"]);
    let x = i["platform"] == "x";
    let n = 1 + h(&format!("n{account}")) as usize % 3;
    let topics = [
        "why renewals slip through the cracks",
        "our new contract dashboard",
        "5 lessons from 200 customer calls",
        "the hidden cost of spreadsheets",
        "what ops teams asked us this quarter",
    ];
    hit(json!((0..n+2).map(|k|{let id=format!("urn:li:activity:{}",h(&format!("{account}{k}"))%1000000000);let age=if k<n{24+k*12}else{200+k*24};json!({"id":if x{h(&format!("{account}{k}")).to_string()}else{id.clone()},"url":if x{format!("https://x.com/i/status/{}",h(&format!("{account}{k}")))}else{format!("https://www.linkedin.com/feed/update/{id}")},"text":format!("On {}",topics[(h(&account)as usize+k)%5]),"at":(now-Duration::hours(age as i64)).to_rfc3339_opts(chrono::SecondsFormat::Millis,true)})}).collect::<Vec<_>>()),0.0015,if x{"mock-x"}else{"mock-linkedin"})
}
fn social_engagers(i: &Value) -> OpResult {
    let post = text(&i["post"]);
    let x = i["platform"] == "x";
    let n = 8 + h(&format!("e{post}")) as usize % 15;
    let first = [
        "Ana", "Ben", "Cara", "Dev", "Eli", "Fay", "Gus", "Hana", "Ivo", "Jun", "Kai", "Lea", "Mo",
        "Nia", "Oto", "Pia", "Raj", "Sol", "Tia", "Uma",
    ];
    let last = [
        "Ruiz", "Okafor", "Lind", "Patel", "Moss", "Chen", "Hale", "Sato", "Park", "Lee", "Kerr",
        "Diaz",
    ];
    let cos = [
        "Northwind Freight",
        "Kestrel Dental",
        "Halcyon Labs",
        "Ridgeway Partners",
        "Brightpath Energy",
        "Orbit Clinics",
        "Clearwave Group",
        "Stonepath Legal",
        "Openfield Health",
        "Swiftline Systems",
        "Marlow Health",
        "Ironbridge Capital",
    ];
    let roles = [
        "Head of Operations",
        "COO",
        "VP Operations",
        "Director of Legal Ops",
        "Head of Finance",
        "Founder",
        "Operations Manager",
        "Student at State University",
        "Recruiter",
        "Account Executive",
        "Marketing Intern",
        "Procurement Lead",
    ];
    hit(json!((0..n).map(|j|{let k=h(&format!("{post}:{j}"))as usize%240;let f=first[k%20];let l=last[k/20%12];let slug=format!("{f}-{l}-{k}").to_lowercase();let role=roles[h(&format!("r{k}"))as usize%12];let co=cos[h(&format!("co{slug}"))as usize%12];let comment=h(&format!("c{post}{j}")).is_multiple_of(3);let dom=format!("{}.com",co.to_lowercase().chars().filter(char::is_ascii_lowercase).collect::<String>());json!({"name":format!("{f} {l}"),"profile_url":if x{format!("https://x.com/{}",slug.replace('-',"_"))}else{format!("https://www.linkedin.com/in/{slug}/")},"headline":if role.contains("Student")||role.contains("Intern"){role.into()}else{format!("{role} at {co}")},"website":if x{json!(format!("https://{dom}"))}else{Value::Null},"kind":if x{"reply"}else if comment{"comment"}else{"reaction"},"text":if comment||x{json!("This is exactly what we're dealing with right now.")}else{Value::Null}})}).collect::<Vec<_>>()),0.003,if x{"mock-x"}else{"mock-linkedin"})
}
