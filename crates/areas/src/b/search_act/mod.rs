//! Search's engine (the app's `lib/store`: its steps and its job clock), run on the company's saved workspace
//! (company_state, key "search"). The state is the app's own JSON document, changed in place as the app's code changes
//! it; this module has no database: the server loads, runs a step or a tick here, starts the jobs asked for, and saves.
//!
//! The app runs this engine in live mode on the server (APP_MODE=live), so only the live paths are here: the demo's
//! stand-ins (made-up research, drafts, competitors) never run on a server.
//!
//! Ids: a step runs with the browser's seed (`<seed>0`, `<seed>1`…, lib/uid.ts withSeed), so the tab's quick copy and
//! this run make the same new ids; without one (the clock) they are random, as `Math.random().toString(36).slice(2, 10)`.

pub mod article;
mod engine;
mod kit;
mod live;
mod page;
mod plan;
mod setup;
mod workspace;

pub use engine::{needs_upgrade, next_due, settle, tick};
pub use kit::{redate, to_page};
pub use live::{Start, job_failed};

use crate::toolkit::js;
use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use serde_json::{Map, Value, json};

/// A step that would throw in the app (a page that isn't there, a value of the wrong kind): the app answers 500.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crash(pub String);
pub type R<T = Value> = Result<T, Crash>;
pub(crate) fn crash<T>(what: &str) -> R<T> {
    Err(Crash(what.to_owned()))
}

/// What one run of the engine works with: the clock, the time zone stamps are written in, the ids it makes and the
/// jobs it asks for.
pub struct Cx {
    /// `Date.now()` for this run (ms).
    pub now: i64,
    /// The server's time zone: seconds east of UTC at an instant (ms). The app's dates and stamps use the process's zone.
    zone: fn(i64) -> i32,
    seed: Option<String>,
    n: u32,
    /// The state's `dayOffset` when the run started (the app's `today()` reads the store before the change lands).
    day_offset: i64,
    /// Whether the company's AI is connected, when the server knows it; None keeps the flag the screens set.
    pub ai: Option<bool>,
    /// The competitor read the server asked for before `readCompetitorsLive` (status and answer); None: not asked.
    pub read: Option<(u16, Value)>,
    /// Jobs asked for in this run (lib/store/live-jobs.ts serverStarts), started by the server before it saves.
    pub starts: Vec<Start>,
}

/// The server's own time zone (with its daylight saving), as the app's process uses it.
pub fn local_zone(ms: i64) -> i32 {
    use chrono::Offset;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map_or(0, |t| t.offset().fix().local_minus_utc())
}

impl Cx {
    pub fn new(now: i64, zone: fn(i64) -> i32, seed: Option<&str>) -> Self {
        Cx {
            now,
            zone,
            seed: seed.map(str::to_owned),
            n: 0,
            day_offset: 0,
            ai: None,
            read: None,
            starts: vec![],
        }
    }
    /// Days counted from the state's own clock (its `dayOffset`), as a run on it does.
    pub fn on_state(mut self, s: &Value) -> Self {
        self.day_offset = s["dayOffset"].as_f64().unwrap_or(0.) as i64;
        self
    }
    /// A new id (lib/uid.ts).
    pub fn uid(&mut self) -> String {
        match &self.seed {
            Some(s) => {
                let id = format!("{s}{}", base36(self.n));
                self.n += 1;
                id
            }
            None => {
                let mut b = [0u8; 8];
                getrandom::fill(&mut b).expect("the system random number source failed");
                let mut x = u64::from_le_bytes(b);
                let mut out = String::new();
                for _ in 0..8 {
                    out.push(char::from_digit((x % 36) as u32, 36).unwrap_or('0'));
                    x /= 36;
                }
                out
            }
        }
    }
    /// The wall-clock time in the server's zone at an instant, as if it were UTC.
    fn local(&self, ms: i64) -> DateTime<Utc> {
        Utc.timestamp_millis_opt(ms + i64::from((self.zone)(ms)) * 1000)
            .single()
            .unwrap_or_default()
    }
    /// `x.setDate(x.getDate() + n)` then `toISOString().slice(0, 10)`: n days on in local time (the hour stays, so a
    /// daylight-saving change can move the UTC date).
    fn shift(&self, ms: i64, n: i64) -> String {
        let wall = ms + i64::from((self.zone)(ms)) * 1000 + n * 86_400_000;
        let guess = wall - i64::from((self.zone)(ms)) * 1000;
        let utc = wall - i64::from((self.zone)(guess)) * 1000;
        Utc.timestamp_millis_opt(utc)
            .single()
            .unwrap_or_default()
            .format("%Y-%m-%d")
            .to_string()
    }
    /// `new Date().toLocaleString("en-US", { day, month: "short", hour, minute })`: "Dec 21, 3:05 PM".
    pub fn stamp(&self) -> String {
        stamp_of(self.local(self.now))
    }
    /// `today()`: `dayOffset` days on from now.
    pub fn today(&self) -> String {
        self.shift(self.now, self.day_offset)
    }
    fn midnight(d: &str) -> Option<i64> {
        let day = NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()?;
        Some(day.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis())
    }
    /// The weekday (0 = Sunday) a date's UTC midnight falls on in the server's zone (`new Date(d).getDay()`).
    fn weekday(&self, d: &str) -> Option<u32> {
        Some(
            self.local(Self::midnight(d)?)
                .weekday()
                .num_days_from_sunday(),
        )
    }
    /// `addDays(d, n)`. An unreadable date throws in the app (`toISOString` of an invalid date).
    pub fn add_days(&self, d: &str, n: i64) -> R<String> {
        match Self::midnight(d) {
            Some(ms) => Ok(self.shift(ms, n)),
            None => crash("Invalid time value"),
        }
    }
    /// `thursday(d)`: the first Thursday on or after a date (in the server's zone, as the app counts it).
    pub fn thursday(&self, d: &str) -> R<String> {
        let Some(wd) = self.weekday(d) else {
            return crash("Invalid time value");
        };
        self.add_days(d, i64::from((4 + 7 - wd) % 7))
    }
}

fn base36(mut n: u32) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut out = vec![];
    while n > 0 {
        out.push(char::from_digit(n % 36, 36).unwrap_or('0'));
        n /= 36;
    }
    out.iter().rev().collect()
}

/// "Dec 21, 3:05 PM" for a time already moved into the wanted zone.
pub fn stamp_of(t: DateTime<Utc>) -> String {
    let h = t.format("%I").to_string();
    let h = h.trim_start_matches('0');
    format!(
        "{} {}, {}:{} {}",
        t.format("%b"),
        t.day(),
        if h.is_empty() { "12" } else { h },
        t.format("%M"),
        t.format("%p")
    )
}

// ---- the state, as the app's JSON ------------------------------------------------------------------------------------

/// `initial()` (lib/store/state.ts).
pub fn initial() -> Value {
    json!({
        "setup": "website", "readingSite": false, "context": null, "proofSources": [], "proof": [],
        "connections": { "searchConsole": false, "claude": false, "publish": null }, "competitors": [], "prompts": [], "cadence": 4,
        "discovery": "idle", "discoveryStep": 0, "candidates": [], "keywordNotes": [], "keywordRound": 1, "pages": [], "rules": [], "paused": false, "notifs": [], "demoSpeed": true, "pending": [], "topics": [], "kwStep": "map",
    })
}
/// `{ ...initial(), ...doc }`.
pub fn with_initial(doc: &Value) -> Value {
    let mut s = initial();
    if let (Some(m), Some(d)) = (s.as_object_mut(), doc.as_object()) {
        for (k, v) in d {
            m.insert(k.clone(), v.clone());
        }
    }
    s
}

pub(crate) fn st(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub(crate) fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}
pub(crate) fn truthy(v: &Value) -> bool {
    js::truthy(v)
}
pub(crate) fn obj(v: &mut Value) -> &mut Map<String, Value> {
    if !v.is_object() {
        *v = json!({});
    }
    v.as_object_mut().expect("an object")
}
/// `x.k = v`.
pub(crate) fn set(v: &mut Value, k: &str, x: Value) {
    obj(v).insert(k.to_owned(), x);
}
/// `x.k = undefined` / `delete x.k` (both leave the key out of the saved copy).
pub(crate) fn unset(v: &mut Value, k: &str) {
    if let Some(m) = v.as_object_mut() {
        m.shift_remove(k);
    }
}
/// `x.k = v` when there is a value, else `x.k = undefined`.
pub(crate) fn set_opt(v: &mut Value, k: &str, x: Option<Value>) {
    match x {
        Some(x) => set(v, k, x),
        None => unset(v, k),
    }
}
/// `x.k ??= []`, then the list.
pub(crate) fn arr<'a>(v: &'a mut Value, k: &str) -> &'a mut Vec<Value> {
    let e = obj(v).entry(k.to_owned()).or_insert_with(|| json!([]));
    if !e.is_array() {
        *e = json!([]);
    }
    e.as_array_mut().expect("a list")
}
/// `x.k ??= {}`, then the object.
pub(crate) fn map_at<'a>(v: &'a mut Value, k: &str) -> &'a mut Map<String, Value> {
    let e = obj(v).entry(k.to_owned()).or_insert_with(|| json!({}));
    obj(e)
}
pub(crate) fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
/// `{ ...a, ...b }` for two objects (anything else spreads as nothing).
pub(crate) fn spread(a: &Value, b: &Value) -> Value {
    let mut m = a.as_object().cloned().unwrap_or_default();
    if let Some(b) = b.as_object() {
        for (k, v) in b {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}
/// The page with this id, as an index (`s.pages.find((p) => p.id === id)`).
pub(crate) fn page_at(s: &Value, id: &str) -> Option<usize> {
    list(&s["pages"])
        .iter()
        .position(|p| p["id"].as_str() == Some(id))
}
/// `findPage(s, id)` followed by a use of it: the app throws when there's no such page.
pub(crate) fn need_page(s: &Value, id: &str) -> R<usize> {
    page_at(s, id).ok_or_else(|| Crash("Cannot read properties of undefined".into()))
}
pub(crate) fn page_mut(s: &mut Value, i: usize) -> &mut Value {
    &mut arr(s, "pages")[i]
}

/// The arguments a step was called with.
pub(crate) struct Args<'a>(pub &'a [Value]);
impl Args<'_> {
    pub fn v(&self, i: usize) -> &Value {
        self.0.get(i).unwrap_or(&Value::Null)
    }
    /// A string argument compared or copied (anything else as JS would turn it into one).
    pub fn s(&self, i: usize) -> String {
        match self.v(i) {
            Value::String(x) => x.clone(),
            Value::Null => String::new(),
            v => js::string(v),
        }
    }
    /// A string argument a string method is called on (`x.trim()`): anything else throws in the app.
    pub fn text(&self, i: usize) -> R<String> {
        match self.v(i) {
            Value::String(x) => Ok(x.clone()),
            _ => crash("not a string"),
        }
    }
    pub fn n(&self, i: usize) -> f64 {
        js::to_number(self.v(i))
    }
    pub fn b(&self, i: usize) -> bool {
        js::truthy(self.v(i))
    }
    /// Missing (undefined) as None.
    pub fn opt(&self, i: usize) -> Option<&Value> {
        self.0.get(i)
    }
}

/// Every step the app's `act` has (lib/store/act.ts). A name not here is "No Search step called …".
pub const STEPS: &[&str] = &[
    // actions-setup.ts
    "reset",
    "startWithWebsite",
    "rereadSite",
    "siteReadOffline",
    "applySiteRead",
    "setMarket",
    "setCompetitorMarket",
    "setMarkets",
    "setSiteCompetitors",
    "applySiteChange",
    "dismissSiteChange",
    "brainFromSite",
    "setOnboard",
    "setOnboardAnswer",
    "adoptCompany",
    "finishOnboarding",
    "editContext",
    "goSetup",
    "connect",
    "syncConnected",
    "setPublish",
    "setPublishTarget",
    "setTool",
    "setPendingDisconnect",
    "removeCompetitor",
    "undoRemoveCompetitor",
    "markCompetitorsRead",
    "toggleCompetitor",
    "addCompetitor",
    "retryCompetitor",
    "setPrompt",
    "addPrompt",
    "editPrompt",
    "trackKeyword",
    "setAiEngines",
    "untrackKeyword",
    "removePrompt",
    "setCadence",
    "finishSetup",
    // actions-plan.ts
    "notRelevant",
    "closePlanSources",
    "relevantAgain",
    "setKwStep",
    "toggleTopic",
    "addTopic",
    "addFromCompetitor",
    "tick",
    "changeMain",
    "split",
    "merge",
    "addOwnKeyword",
    "notFor",
    "bringBack",
    "addKeywordNote",
    "removeKeywordNote",
    "sendKeywordNotes",
    "answerKeywordNote",
    "noteOk",
    "makeRule",
    "newContent",
    "candidateIds",
    "planKeywords",
    "planIdea",
    "approveKeywords",
    "move",
    "doNext",
    "findKeywordIdeas",
    "setMode",
    "setCheck",
    "startPage",
    "startOn",
    "backToIdeas",
    "addOwn",
    "importPlan",
    "setDownload",
    "addPageNotes",
    "doneNeed",
    "approveBrief",
    "pausePage",
    "removePage",
    "bringBackPage",
    "editQueuedKeyword",
    "mergePages",
    "approveProposed",
    "rejectProposed",
    "pauseAll",
    "removeRule",
    // actions-workspace.ts
    "setNewSearch",
    "clearToast",
    "notify",
    "setWatch",
    "dismissChange",
    "undismissChange",
    "shareIt",
    "shareCoverage",
    "editRepurpose",
    "markRepurpose",
    "setRepurpose",
    "addRepurpose",
    "removeRepurpose",
    "remakeRepurpose",
    "startRepurpose",
    "editShare",
    "markShared",
    "markDone",
    "draftOutreach",
    "editOutreach",
    "markOutreachSent",
    "unmarkOutreachSent",
    "dropOutreach",
    "invite",
    "setRole",
    "setAccess",
    "inviteCard",
    "cancelInvite",
    "resendInvite",
    "addInviteLink",
    "revokeInviteLink",
    "acceptInviteLink",
    "setDomainJoin",
    "setMemberCard",
    "setViewAs",
    "setHome",
    "assignCard",
    "markSeen",
    "replayIntro",
    "brainSeed",
    "brainPin",
    "brainEdit",
    "brainDelete",
    "brainUndoDelete",
    "brainOk",
    "brainKeepEdited",
    "brainUsed",
    "brainSeen",
    "brainAdd",
    "brainKeepConflict",
    "brainUndoReplace",
    "knowSeed",
    "knowAdd",
    "knowKind",
    "knowRemove",
    "knowUndo",
    "knowSync",
    "removeMember",
    // actions-page.ts
    "excludeSerp",
    "answerProof",
    "useProofItem",
    "answerExampleFlag",
    "removePlaceholder",
    "addNote",
    "removeNote",
    "sendNotes",
    "reopenNote",
    "forceNote",
    "answerNeeds",
    "fixFlag",
    "dismissFlag",
    "editBlock",
    "setBlockImage",
    "restoreVersion",
    "changeAngle",
    "setMeta",
    "pickTitle",
    "linkIn",
    "askTeammate",
    "cancelAsk",
    "pickMeaning",
    "writeYourself",
    "confirmReplace",
    "approvePage",
    "publishAgain",
    "exported",
    "markLive",
    "approveAsDownload",
    "switchToExport",
    "publishToSite",
    "prMerged",
    "refreshPage",
    "setReviewSeen",
    "readAll",
    "advanceWeek",
    "setBasis",
    "insertBlock",
    "okCompetitors",
    "setBlockKind",
    "deleteBlock",
    "applyEdits",
    "placeLinks",
    "unplaceLink",
    "share",
    "runPageCheck",
    "runTool",
    "sharePageCheck",
    "setGoal",
    "setAuditPages",
    "addCandidate",
    "runAudit",
    "setAuditChoice",
    "improveFromAudit",
    "outlineMove",
    "outlineRemove",
    "outlineRename",
    "outlineAdd",
    // actions-import.ts, actions-publish.ts
    "importContent",
    "checkTop",
    "setTitle",
    "prStatus",
    "recheckAfterMerge",
    // act.ts
    "dismissStop",
    "addMoney",
    "readCompetitorsLive",
];

/// Run one step on the state. `Ok` is what the step returns (`null` for nothing, left out of the answer).
pub fn act(cx: &mut Cx, s: &mut Value, name: &str, args: &[Value]) -> R {
    cx.day_offset = s["dayOffset"].as_f64().unwrap_or(0.) as i64;
    let a = Args(args);
    if let Some(r) = setup::run(cx, s, name, &a) {
        return r;
    }
    if let Some(r) = plan::run(cx, s, name, &a) {
        return r;
    }
    if let Some(r) = workspace::run(cx, s, name, &a) {
        return r;
    }
    if let Some(r) = page::run(cx, s, name, &a) {
        return r;
    }
    match name {
        "dismissStop" => {
            let id = a.s(0);
            let stops: Vec<Value> = list(&s["stops"])
                .iter()
                .map(|x| {
                    if x["id"].as_str() == Some(id.as_str()) {
                        spread(x, &json!({ "done": true }))
                    } else {
                        x.clone()
                    }
                })
                .collect();
            set(s, "stops", Value::Array(stops));
            Ok(Value::Null)
        }
        // The browser's event: nothing happens on the server.
        "addMoney" => Ok(Value::Null),
        "readCompetitorsLive" => Ok(live::read_competitors_live(cx, s, a.v(0))),
        _ => Ok(Value::Null),
    }
}

#[cfg(test)]
mod tests;
