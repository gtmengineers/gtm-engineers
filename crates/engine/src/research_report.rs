use crate::{registry::h, text};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
pub const REPORT_SHORT_USD: f64 = 0.005;
pub const REPORT_FULL_USD: f64 = 0.01;
pub fn mock_report(company: &str, domain: &str, opts: &Value, now: DateTime<Utc>) -> (Value, f64) {
    let company = if company.is_empty() { domain } else { company };
    let full = opts["length"] != "short";
    let length = if full { "full" } else { "short" };
    let x = h(if domain.is_empty() { company } else { domain }) as usize;
    let site = format!("https://{domain}");
    let slug = domain.split('.').next().unwrap_or("");
    let what = [
        "project and resource planning software to services firms",
        "a billing platform to mid-size B2B teams",
        "design and brand work to consumer and retail brands",
        "legal services to small and mid-size businesses",
        "logistics software to freight and warehouse teams",
    ];
    let motion = [
        "Founder-led sales with 2 account directors; work comes from referrals and pitches; billed as a monthly retainer.",
        "A sales team of 3 SDRs and 6 AEs on LinkedIn; a public pricing page with three tiers.",
        "Inbound and partner referrals; fixed-fee engagements renewed yearly.",
        "A small sales team led by the COO; quotes per project, no public pricing.",
    ];
    let gaps = [
        "Client and vendor contracts sit in shared drives with no named owner.",
        "Renewal dates live with each account lead; nothing alerts before a notice date.",
        "Fast hiring after the raise; finance owns a growing pile of vendor contracts.",
        "Two offices, two sets of contracts, no single list.",
    ];
    let signals = [
        (
            "Hiring a contracts manager to own client and vendor agreements",
            true,
        ),
        ("Opened a second office", false),
        ("Raised a Series A", false),
        ("Named a new Head of Operations", false),
        ("Hiring an operations coordinator", true),
        ("Launched a new service line", false),
        ("Hiring a procurement analyst", true),
    ];
    let tick = now.timestamp().div_euclid(3 * 86400);
    let mut picks = vec![];
    for p in [x % 7, (x + 2) % 7, (x + 3 + tick as usize) % 7] {
        if !picks.contains(&p) {
            picks.push(p)
        }
    }
    picks.truncate(if full { 3 } else { 2 });
    let found=picks.iter().enumerate().map(|(i,p)|{
        let (t,hiring)=signals[*p];
        let back=DateTime::from_timestamp((tick-1-(*p as i64%4))*3*86400,0);
        // The two standing signals are dated a few weeks back (recent, so there's something worth acting on); the
        // dates are fixed per signal, so the same signal reads the same on every check.
        let text=if i<2{t.to_owned()}else{format!("{t} ({})",back.map(|d|d.format("%b %-d").to_string()).unwrap_or_default())};
        let date=if i<2{now-chrono::Duration::days((x%27+1+i*14) as i64)}else{back.unwrap_or(now)};
        let mut s=json!({"text":text,"source":if hiring{format!("https://www.linkedin.com/jobs/view/{}",x%9000+p)}else{format!("{site}/news")},"date":date.format("%Y-%m-%d").to_string()});if hiring{s["hiring"]=json!(true)}s
    }).collect::<Vec<_>>();
    let checks=opts["checks"].as_array().into_iter().flatten().map(text).map(|s|s.trim().to_owned()).filter(|s|!s.is_empty()).take(3).enumerate().map(|(i,q)|json!({"q":q,"answer":(["yes","no","can't tell"][(x>>(i+1))%3]),"source":site})).collect::<Vec<_>>();
    let source = found
        .iter()
        .find(|s| s["hiring"] == true)
        .map_or(site.clone(), |s| text(&s["source"]));
    (
        json!({"length":length,"summary":format!("{company} sells {}. {}.",what[x%5],signals[picks[0]].0),"business":{"text":format!("{company} sells {}, with about {} people.",what[x%5],40+x%260),"source":site},"motion":{"text":motion[x%4],"source":format!("https://www.linkedin.com/company/{slug}")},"signals":found,"gaps":{"text":gaps[(x>>3)%4],"source":source},"checks":checks,"citations":[{"title":format!("{company} home page"),"url":site},{"title":format!("{company} on LinkedIn"),"url":format!("https://www.linkedin.com/company/{slug}")}]}),
        if full {
            REPORT_FULL_USD
        } else {
            REPORT_SHORT_USD
        },
    )
}
