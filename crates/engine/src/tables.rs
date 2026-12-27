use crate::{ColumnRecord, Result, RowValues, bad, id, template, text};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColumnSpec {
    pub key: String,
    pub name: String,
    pub kind: String,
    #[serde(default = "empty")]
    pub config: Value,
    pub run_condition: Option<String>,
}
fn empty() -> Value {
    json!({})
}
pub async fn create_workspace(db: &PgPool, name: &str) -> Result<Uuid> {
    Ok(
        sqlx::query_scalar("insert into workspaces(name) values($1) returning id")
            .bind(name)
            .fetch_one(db)
            .await?,
    )
}
pub async fn create_table(
    db: &PgPool,
    workspace: &str,
    name: &str,
    entity_type: &str,
) -> Result<Uuid> {
    let mut tx = db.begin().await?;
    let table: Uuid = sqlx::query_scalar(
        "insert into tables(workspace_id,name,entity_type) values($1,$2,$3) returning id",
    )
    .bind(id(workspace)?)
    .bind(name)
    .bind(entity_type)
    .fetch_one(&mut *tx)
    .await?;
    let base = match entity_type {
        "company" => vec![
            ("company", "Company"),
            ("domain", "Domain"),
            ("employees", "Employees"),
            ("country", "Country"),
        ],
        "person" => vec![
            ("full_name", "Name"),
            ("title", "Title"),
            ("company", "Company"),
            ("domain", "Domain"),
            ("email", "Email"),
            ("linkedin", "LinkedIn"),
        ],
        _ => vec![],
    };
    sqlx::query("insert into columns(table_id,key,name,kind,position) select $1,k,n,'input',(p-1)::int from unnest($2::text[],$3::text[]) with ordinality x(k,n,p)")
        .bind(table).bind(base.iter().map(|x|x.0).collect::<Vec<_>>()).bind(base.iter().map(|x|x.1).collect::<Vec<_>>()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(table)
}
pub async fn get_table(db: &PgPool, table: &str) -> Result<Value> {
    Ok(
        sqlx::query_scalar("select to_jsonb(t) from tables t where id=$1")
            .bind(id(table)?)
            .fetch_one(db)
            .await?,
    )
}
pub async fn list_tables(db: &PgPool, workspace: &str, limit: i64) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("select jsonb_build_object('id',t.id,'name',t.name,'created_at',t.created_at,'row_count',(select count(*) from rows r where r.table_id=t.id)) from tables t where workspace_id=$1 order by created_at desc limit $2").bind(id(workspace)?).bind(limit.clamp(1,10000)).fetch_all(db).await?)
}
pub async fn get_columns(db: &PgPool, table: &str) -> Result<Vec<ColumnRecord>> {
    sqlx::query("select * from columns where table_id=$1 order by position limit 10000")
        .bind(id(table)?)
        .fetch_all(db)
        .await?
        .iter()
        .map(|r| ColumnRecord::read(r).map_err(Into::into))
        .collect()
}
pub fn validate_column_config(kind: &str, c: &Value) -> Result<()> {
    let err = match kind {
        "input" => None,
        "wait"
            if c["minutes"]
                .as_f64()
                .or_else(|| c["minutes"].as_str().and_then(|s| s.parse().ok()))
                .is_none_or(|n| n < 1.) =>
        {
            Some("wait needs config.minutes")
        }
        "step" if !c["step_id"].is_string() => Some("step needs config.step_id"),
        "formula" if !c["expr"].is_string() => Some("formula needs config.expr"),
        "enrichment" => {
            crate::registry::get_operation(c["op"].as_str().unwrap_or(""))?;
            if c.get("input").is_none_or(|v| !template::is_truthy(v)) {
                Some("enrichment needs config.input mapping")
            } else {
                None
            }
        }
        "waterfall" => {
            let steps = c["steps"]
                .as_array()
                .filter(|a| !a.is_empty())
                .ok_or_else(|| bad("waterfall needs config.steps"))?;
            for s in steps.iter().chain(c.get("verify")) {
                crate::registry::get_operation(s["op"].as_str().unwrap_or(""))?;
            }
            None
        }
        "ai" if !c["prompt"].is_string() => Some("ai needs config.prompt"),
        "judge" if !c["question"].is_string() => Some("judge needs config.question"),
        "judge"
            if c["accept_above"]
                .as_f64()
                .zip(c["reject_below"].as_f64())
                .is_none_or(|(a, b)| a <= b) =>
        {
            Some("judge needs accept_above > reject_below")
        }
        "research" if !c["question"].is_string() => Some("research needs config.question"),
        "lookup"
            if !c["endpoint"].is_string()
                || c.get("input").is_none_or(|v| !template::is_truthy(v)) =>
        {
            Some("lookup needs config.endpoint and config.input (see list_lookups)")
        }
        "api" if !c["url"].as_str().is_some_and(|s| s.starts_with("https://")) => {
            Some("api needs config.url starting with https://")
        }
        "api"
            if c.get("method").is_some_and(|v| {
                !["GET", "POST", "PUT", "PATCH"].contains(&v.as_str().unwrap_or(""))
            }) =>
        {
            Some("api method must be GET, POST, PUT or PATCH")
        }
        "code"
            if !c["code"].as_str().is_some_and(|s| {
                regex::Regex::new(r"return\b")
                    .expect("constant regex")
                    .is_match(s)
            }) =>
        {
            Some("code needs config.code, the body of function(row) with a return")
        }
        "link"
            if ["table_id", "there", "match"]
                .iter()
                .any(|k| !c[*k].is_string()) =>
        {
            Some(
                "link needs config.table_id, config.match (a value from this row) and config.there (a column there)",
            )
        }
        "action"
            if ![
                "crm",
                "slack",
                "write_table",
                "webhook",
                "app",
                "audience",
                "own",
                "sequencer",
                "http",
                "hubspot",
                "lead",
                "archive",
            ]
            .contains(&c["action"].as_str().unwrap_or("")) =>
        {
            Some("action needs a known action")
        }
        "branch" => {
            if let Some(a) = c["rules"].as_array() {
                if a.iter()
                    .any(|r| !template::is_truthy(&r["label"]) || !r["when"].is_string())
                {
                    Some("branch rules need {label, when}")
                } else {
                    None
                }
            } else if c["ai"]["question"].is_string()
                && c["ai"]["labels"].as_array().is_some_and(|a| a.len() >= 2)
            {
                None
            } else {
                Some(
                    "branch needs config.rules [{label, when}] and else, or config.ai {question, labels}",
                )
            }
        }
        "wait" | "step" | "formula" | "ai" | "judge" | "research" | "lookup" | "api" | "code"
        | "link" | "action" => None,
        _ => return Err(bad(format!("Unknown column kind {kind}"))),
    };
    err.map_or(Ok(()), |s| Err(bad(s)))
}
fn valid_key(k: &str) -> bool {
    k.len() <= 41
        && k.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && k.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
pub async fn add_column(db: &PgPool, table: &str, s: &ColumnSpec) -> Result<ColumnRecord> {
    if !valid_key(&s.key) {
        return Err(bad(format!(
            "Column key \"{}\" must be lowercase letters, digits and underscores",
            s.key
        )));
    }
    validate_column_config(&s.kind, &s.config)?;
    let mut tx = db.begin().await?;
    sqlx::query("select id from tables where id=$1 for update")
        .bind(id(table)?)
        .fetch_one(&mut *tx)
        .await?;
    let rows = sqlx::query("select * from columns where table_id=$1 order by position limit 10000")
        .bind(id(table)?)
        .fetch_all(&mut *tx)
        .await?;
    let cols = rows
        .iter()
        .map(ColumnRecord::read)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if cols.iter().any(|c| c.key == s.key) {
        return Err(bad(format!("Column {} already exists", s.key)));
    }
    let deps = template::step_refs(&s.kind, &s.config, s.run_condition.as_deref());
    let missing = deps
        .iter()
        .filter(|k| !cols.iter().any(|c| &c.key == *k))
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(bad(format!(
            "Column {} references unknown columns: {}",
            s.key,
            missing.join(", ")
        )));
    }
    let pos = cols.iter().map(|c| c.position).max().map_or(0, |n| n + 1);
    let r=sqlx::query("insert into columns(table_id,key,name,kind,config,run_condition,depends_on,position) values($1,$2,$3,$4,$5,$6,$7,$8) returning *")
        .bind(id(table)?).bind(&s.key).bind(&s.name).bind(&s.kind).bind(&s.config).bind(&s.run_condition).bind(&deps).bind(pos).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(ColumnRecord::read(&r)?)
}
pub async fn update_column(
    db: &PgPool,
    table: &str,
    key: &str,
    patch: &Value,
    keep_values: bool,
) -> Result<ColumnRecord> {
    let mut tx = db.begin().await?;
    let r = sqlx::query("select * from columns where table_id=$1 and key=$2 for update")
        .bind(id(table)?)
        .bind(key)
        .fetch_one(&mut *tx)
        .await?;
    let col = ColumnRecord::read(&r)?;
    let config = patch
        .get("config")
        .filter(|v| !v.is_null())
        .unwrap_or(&col.config);
    validate_column_config(&col.kind, config)?;
    let condition = patch
        .get("run_condition")
        .map_or(col.run_condition.as_deref(), Value::as_str);
    let deps = template::step_refs(&col.kind, config, condition);
    let r=sqlx::query("update columns set name=$3,config=$4,run_condition=$5,depends_on=$6,version=version+$7 where table_id=$1 and key=$2 returning *")
        .bind(id(table)?).bind(key).bind(patch["name"].as_str().unwrap_or(&col.name)).bind(config).bind(condition).bind(deps).bind(i32::from(!keep_values)).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(ColumnRecord::read(&r)?)
}
pub async fn delete_rows(db: &PgPool, table: &str, rows: &[Uuid]) -> Result<u64> {
    Ok(
        sqlx::query("delete from rows where table_id=$1 and id=any($2)")
            .bind(id(table)?)
            .bind(rows)
            .execute(db)
            .await?
            .rows_affected(),
    )
}
pub async fn delete_column(db: &PgPool, table: &str, key: &str) -> Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("select id from tables where id=$1 for update")
        .bind(id(table)?)
        .fetch_one(&mut *tx)
        .await?;
    let used:Vec<String>=sqlx::query_scalar("select key from columns where table_id=$1 and $2=any(depends_on) order by position limit 10000").bind(id(table)?).bind(key).fetch_all(&mut *tx).await?;
    if !used.is_empty() {
        return Err(bad(format!(
            "Cannot delete {key}: used by {}",
            used.join(", ")
        )));
    }
    sqlx::query("delete from columns where table_id=$1 and key=$2")
        .bind(id(table)?)
        .bind(key)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
fn safe_key(k: &str) -> String {
    let mut out = String::new();
    for c in k.trim().to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
            out.push(c)
        } else if !out.ends_with('_') {
            out.push('_')
        }
    }
    out.trim_matches('_').into()
}
pub async fn add_rows(db: &PgPool, table: &str, records: &[Value], source: &str) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }
    let tid = id(table)?;
    let mut tx = db.begin().await?;
    let brief: Value = sqlx::query_scalar("select brief from tables where id=$1 for update")
        .bind(tid)
        .fetch_one(&mut *tx)
        .await?;
    // New columns in the order their fields first appear (as Node), after the ones already there.
    let have: Vec<String> = sqlx::query_scalar("select key from columns where table_id=$1")
        .bind(tid)
        .fetch_all(&mut *tx)
        .await?;
    let mut headers: Vec<(String, String)> = vec![];
    for rec in records {
        if let Some(o) = rec.as_object() {
            for k in o.keys() {
                let safe = safe_key(k);
                if k != "_source"
                    && valid_key(&safe)
                    && !have.contains(&safe)
                    && !headers.iter().any(|(s, _)| *s == safe)
                {
                    headers.push((safe, k.trim().to_owned()));
                }
            }
        }
    }
    let keys = headers.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    let names = headers
        .iter()
        .map(|(safe, k)| {
            if safe == k {
                let s = safe.replace('_', " ");
                format!("{}{}", s[..1].to_uppercase(), &s[1..])
            } else {
                k.clone()
            }
        })
        .collect::<Vec<_>>();
    sqlx::query("insert into columns(table_id,key,name,kind,position) select $1,k,n,'input',coalesce((select max(position)+1 from columns where table_id=$1),0)+(p-1)::int from unnest($2::text[],$3::text[]) with ordinality x(k,n,p) on conflict(table_id,key) do nothing")
        .bind(tid).bind(keys).bind(names).execute(&mut *tx).await?;
    let cols = sqlx::query("select * from columns where table_id=$1 order by position limit 10000")
        .bind(tid)
        .fetch_all(&mut *tx)
        .await?
        .iter()
        .map(ColumnRecord::read)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    // Matching and within-batch deduplication are SQL operations under the table lock.
    let payload = Value::Array(records.to_vec());
    let accepted:Vec<Value>=sqlx::query_scalar("with incoming as (select v,n from jsonb_array_elements($1) with ordinality x(v,n)), fresh as (select v,n,row_number() over(partition by lower(trim(v->>$3)) order by n) as dup from incoming where $3::text is null or not exists(select 1 from cells c join columns col on col.id=c.column_id where c.table_id=$2 and col.key=$3 and lower(trim(c.value->>'display'))=lower(trim(v->>$3)))) select v from fresh where $3::text is null or v->>$3 is null or dup=1 order by n")
        .bind(payload).bind(tid).bind(brief["dedupe_key"].as_str()).fetch_all(&mut *tx).await?;
    let mut added: Vec<Uuid> = Vec::with_capacity(accepted.len());
    for chunk in accepted.chunks(1000) {
        let ids = chunk.iter().map(|_| Uuid::new_v4()).collect::<Vec<_>>();
        added.extend(&ids);
        let data = chunk
            .iter()
            .map(|r| r.get("_source").unwrap_or(r).clone())
            .collect::<Vec<_>>();
        sqlx::query("insert into rows(id,table_id,source,data) select id,$1,$2,data from unnest($3::uuid[],$4::jsonb[]) with ordinality x(id,data,n) order by n").bind(tid).bind(source).bind(&ids).bind(data).execute(&mut *tx).await?;
        let mut cr = vec![];
        let mut cc = vec![];
        let mut cv = vec![];
        let mut versions = vec![];
        for (i, rec) in chunk.iter().enumerate() {
            if let Some(o) = rec.as_object() {
                for (k, v) in o {
                    if let Some(c) = cols
                        .iter()
                        .find(|c| c.key == safe_key(k) && c.kind == "input")
                    {
                        cr.push(ids[i]);
                        cc.push(c.id);
                        cv.push(json!({"display":text(v),"data":v}));
                        versions.push(c.version)
                    }
                }
            }
        }
        sqlx::query("insert into cells(row_id,column_id,table_id,status,value,column_version,payer) select r,col,$1,'done',v,ver,'included' from unnest($2::uuid[],$3::uuid[],$4::jsonb[],$5::int[]) x(r,col,v,ver) on conflict(row_id,column_id) do update set value=excluded.value")
            .bind(tid).bind(cr).bind(cc).bind(cv).bind(versions).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    // Columns set to "Run on new rows automatically" start on these (Node: outbound/columns autoRun).
    let auto: Vec<String> = cols
        .iter()
        .filter(|c| c.kind != "input" && truthy(&c.config["auto_run"]))
        .map(|c| c.key.clone())
        .collect();
    if !auto.is_empty() && !added.is_empty() {
        crate::runs::create_run(db, table, &auto, "auto", Some(&added), false).await?;
    }
    Ok(accepted.len())
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
pub async fn row_values(db: &PgPool, row: &str) -> Result<RowValues> {
    let source: Value = sqlx::query_scalar("select data from rows where id=$1")
        .bind(id(row)?)
        .fetch_one(db)
        .await?;
    let cells=sqlx::query("select col.key,c.status,c.value from cells c join columns col on col.id=c.column_id where c.row_id=$1 limit 10000").bind(id(row)?).fetch_all(db).await?;
    let mut out = RowValues::new();
    out.insert("_source".into(), source);
    out.insert("row_id".into(), json!(row));
    for c in cells {
        let v: Option<Value> = c.try_get("value")?;
        let st: String = c.try_get("status")?;
        out.insert(
            c.try_get("key")?,
            if st == "done" {
                v.as_ref()
                    .and_then(|v| {
                        v.get("data")
                            .filter(|v| !v.is_null())
                            .or_else(|| v.get("display"))
                    })
                    .cloned()
                    .unwrap_or(Value::Null)
            } else {
                Value::Null
            },
        );
    }
    Ok(out)
}
#[derive(Default, Serialize, Deserialize)]
pub struct ViewQuery {
    #[serde(default)]
    pub filters: Vec<Value>,
    pub sort: Option<Value>,
    #[serde(default)]
    pub sorts: Vec<Value>,
    pub search: Option<String>,
    pub ids: Option<Vec<Uuid>>,
    pub archived: Option<bool>,
}
pub async fn table_view(
    db: &PgPool,
    table: &str,
    offset: i64,
    limit: i64,
    options: Option<&ViewQuery>,
) -> Result<Value> {
    let t = get_table(db, table).await?;
    let columns = get_columns(db, table).await?;
    let tid = id(table)?;
    let default = ViewQuery::default();
    let o = options.unwrap_or(&default);
    let (rows, matching) = if options.is_some() {
        matching_rows(db, tid, &columns, o, offset, limit).await?
    } else {
        let rows:Vec<Value>=sqlx::query_scalar("select jsonb_build_object('id',r.id,'created_at',r.created_at,'archived',r.archived_at is not null,'entity_id',r.data->>'entity_id','abm_id',r.data->>'abm_id') from rows r where table_id=$1 order by position offset $2 limit $3")
            .bind(tid).bind(offset.max(0)).bind(limit.clamp(1,10000)).fetch_all(db).await?;
        (rows, 0)
    };
    let ids = rows
        .iter()
        .filter_map(|r| r["id"].as_str().and_then(|s| Uuid::parse_str(s).ok()))
        .collect::<Vec<_>>();
    let cells=sqlx::query("select row_id,column_id,status,value,error,column_version,updated_at from cells where row_id=any($1) limit 1000000").bind(&ids).fetch_all(db).await?;
    let mut output = vec![];
    for r in rows {
        let mut values = serde_json::Map::new();
        let mut updated: Option<chrono::DateTime<chrono::Utc>> = None;
        for c in cells
            .iter()
            .filter(|c| c.get::<Uuid, _>("row_id").to_string() == r["id"].as_str().unwrap_or(""))
        {
            let cid: Uuid = c.try_get("column_id")?;
            let Some(col) = columns.iter().find(|col| col.id == cid) else {
                continue;
            };
            let st: String = c.try_get("status")?;
            let ver: Option<i32> = c.try_get("column_version")?;
            let v: Option<Value> = c.try_get("value")?;
            let v = v.unwrap_or(Value::Null);
            let at: chrono::DateTime<chrono::Utc> = c.try_get("updated_at")?;
            updated = Some(updated.map_or(at, |u| u.max(at)));
            values.insert(col.key.clone(),json!({"status":if st=="done"&&ver.is_some_and(|v|v<col.version){"stale"}else{&st},"display":v["display"].as_str().unwrap_or(""),"data":v["data"],"error":if st=="on_hold"{None}else{c.try_get::<Option<String>,_>("error")?},"at":at.to_rfc3339_opts(chrono::SecondsFormat::Millis,true)}));
        }
        let mut record = json!({"id":r["id"],"cells":values,"added":r["created_at"]});
        if r["archived"] == true {
            record["archived"] = json!(true)
        }
        if let Some(updated) = updated {
            record["changed"] = json!(updated.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        }
        if !r["entity_id"].is_null() || !r["abm_id"].is_null() {
            let mut src = serde_json::Map::new();
            for k in ["entity_id", "abm_id"] {
                if !r[k].is_null() {
                    src.insert(k.into(), r[k].clone());
                }
            }
            record["src"] = json!(src)
        }
        output.push(record);
    }
    let counts=sqlx::query("select count(*) filter(where archived_at is null)::int as n,count(*) filter(where archived_at is not null)::int as archived from rows where table_id=$1").bind(tid).fetch_one(db).await?;
    let runs:Vec<Value>=sqlx::query_scalar("select jsonb_build_object('id',id,'status',status,'total',total,'done',done,'column_keys',column_keys,'created_at',created_at) from runs where table_id=$1 order by created_at desc limit 5").bind(tid).fetch_all(db).await?;
    let mut stats: serde_json::Map<String, Value> = columns
        .iter()
        .map(|c| (c.key.clone(), json!({"found":0,"ran":0})))
        .collect();
    for r in sqlx::query("select col.key,c.status,count(*)::int as n from cells c join columns col on col.id=c.column_id where c.table_id=$1 group by col.key,c.status").bind(tid).fetch_all(db).await? {
        let k:String=r.try_get("key")?;let s:String=r.try_get("status")?;let n:i32=r.try_get("n")?;
        if s=="skipped"||s=="empty"{continue}
if let Some(st)=stats.get_mut(&k){if s=="done"{st["found"]=json!(st["found"].as_i64().unwrap_or(0)+i64::from(n))}
if s!="queued"&&s!="running"{st["ran"]=json!(st["ran"].as_i64().unwrap_or(0)+i64::from(n))}}
    }
    let wf = columns
        .iter()
        .filter(|c| c.kind == "waterfall")
        .map(|c| c.id)
        .collect::<Vec<_>>();
    if !wf.is_empty() {
        for r in sqlx::query("select column_id,(select s->>'provider' from jsonb_array_elements(coalesce(value->'data'->'chain','[]'::jsonb)) with ordinality e(s,i) where not coalesce((s->>'verify')::boolean,false) and s->>'result'='found' order by i desc limit 1) as who,count(*)::int as n from cells where table_id=$1 and column_id=any($2) and status='done' group by 1,2").bind(tid).bind(wf).fetch_all(db).await?{
        let cid:Uuid=r.try_get("column_id")?;if let Some(c)=columns.iter().find(|c|c.id==cid){let who:Option<String>=r.try_get("who")?;let st=&mut stats[&c.key];if !st["by"].is_object(){st["by"]=json!({})}st["by"][who.as_deref().unwrap_or("Not recorded")]=json!(r.try_get::<i32,_>("n")?);}
    }
    }
    let public = columns
        .iter()
        .map(|c| {
            let mut v = serde_json::to_value(c)?;
            if let Some(o) = v["config"].as_object_mut() {
                o.remove("max_cost_usd");
                o.remove("fallback");
            }
            Ok(v)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut out = json!({"table":t,"columns":public,"rows":output,"total_rows":counts.try_get::<i32,_>("n")?,"runs":runs,"stats":stats});
    let archived: i32 = counts.try_get("archived")?;
    if archived > 0 {
        out["archived_rows"] = json!(archived)
    }
    if options.is_some() {
        out["matching"] = json!(matching);
        out["offset"] = json!(offset)
    }
    Ok(out)
}

async fn matching_rows(
    db: &PgPool,
    tid: Uuid,
    columns: &[ColumnRecord],
    o: &ViewQuery,
    offset: i64,
    limit: i64,
) -> Result<(Vec<Value>, i64)> {
    // Filter descriptors are data. No user string is interpolated into SQL.
    let filters = o
        .filters
        .iter()
        .filter(|f| columns.iter().any(|c| c.key == f["col"]))
        .filter(|f| match f["op"].as_str().unwrap_or("") {
            "contains" => !text(&f["value"]).trim().is_empty(),
            "gt" | "lt" => text(&f["value"]).trim().parse::<f64>().is_ok(),
            "any" | "none" => text(&f["value"]).lines().any(|s| !s.trim().is_empty()),
            "is" | "not" | "filled" | "empty" => true,
            _ => false,
        })
        .cloned()
        .collect::<Vec<_>>();
    let base = r#"with filters as (select f,coalesce((f->>'g')::int,0) as g from jsonb_array_elements($2::jsonb) x(f)), matched as (
    select r.* from rows r where r.table_id=$1 and (r.archived_at is not null)=$5
      and ($4::uuid[] is null or r.id=any($4))
      and ($3::text='' or exists(select 1 from cells c where c.row_id=r.id and lower(c.value->>'display') like '%'||$3||'%'))
      and (not exists(select 1 from filters) or exists(
        select 1 from filters f group by f.g having bool_and(
          case when f.f->>'op' in ('not','none','empty') then not exists(
            select 1 from cells c join columns col on col.id=c.column_id where c.row_id=r.id and col.key=f.f->>'col' and c.status='done' and
              case f.f->>'op' when 'not' then lower(trim(c.value->>'display'))=lower(trim(coalesce(f.f->>'value','')))
                when 'none' then lower(trim(c.value->>'display')) in (select lower(trim(v)) from regexp_split_to_table(coalesce(f.f->>'value',''),E'\n') v where trim(v)<>'')
                else lower(trim(c.value->>'display'))<>'' end)
          else exists(select 1 from cells c join columns col on col.id=c.column_id where c.row_id=r.id and col.key=f.f->>'col' and c.status='done' and
            case f.f->>'op'
              when 'is' then lower(trim(c.value->>'display'))=lower(trim(coalesce(f.f->>'value','')))
              when 'contains' then lower(trim(c.value->>'display')) like '%'||lower(trim(f.f->>'value'))||'%'
              when 'any' then lower(trim(c.value->>'display')) in (select lower(trim(v)) from regexp_split_to_table(coalesce(f.f->>'value',''),E'\n') v where trim(v)<>'')
              when 'filled' then lower(trim(c.value->>'display'))<>''
              when 'gt' then case when regexp_replace(c.value->>'display','[^0-9.-]','','g') ~ '^-?[0-9]+(\.[0-9]+)?$' then regexp_replace(c.value->>'display','[^0-9.-]','','g')::numeric>(f.f->>'value')::numeric else false end
              when 'lt' then case when regexp_replace(c.value->>'display','[^0-9.-]','','g') ~ '^-?[0-9]+(\.[0-9]+)?$' then regexp_replace(c.value->>'display','[^0-9.-]','','g')::numeric<(f.f->>'value')::numeric else false end
              else false end) end)
      )) ) "#;
    let search = o.search.as_deref().unwrap_or("").trim().to_lowercase();
    let ids = o.ids.as_deref().filter(|a| !a.is_empty());
    let archived = o.archived.unwrap_or(false);
    let count: i64 = sqlx::query_scalar(&format!("{base} select count(*) from matched"))
        .bind(tid)
        .bind(json!(filters))
        .bind(&search)
        .bind(ids)
        .bind(archived)
        .fetch_one(db)
        .await?;
    let sorts = o
        .sort
        .iter()
        .chain(o.sorts.iter())
        .take(20)
        .cloned()
        .collect::<Vec<_>>();
    let mut joins = String::new();
    let mut order = vec![];
    for (i, s) in sorts.iter().enumerate() {
        let dir = if s["dir"] == "desc" { "desc" } else { "asc" };
        match s["col"].as_str().unwrap_or("") {
            "__created" => order.push(format!("r.created_at {dir},r.position {dir}")),
            "__updated" => order.push(format!(
                "(select max(u.updated_at) from cells u where u.row_id=r.id) {dir} nulls last"
            )),
            key if columns.iter().any(|c| c.key == key) => {
                joins.push_str(&format!(" left join lateral (select c.value->>'display' as d from cells c join columns col on col.id=c.column_id where c.row_id=r.id and c.status='done' and col.key=($6::jsonb->{i}->>'col')) sc{i} on true"));
                order.push(format!(r"(sc{i}.d is null or trim(sc{i}.d)=''),case when regexp_replace(sc{i}.d,'[^0-9.-]','','g') ~ '^-?[0-9]+(\.[0-9]+)?$' and sc{i}.d ~ '^[\s0-9.,$%-]+$' then regexp_replace(sc{i}.d,'[^0-9.-]','','g')::numeric end {dir} nulls last,lower(sc{i}.d) {dir}"));
            }
            _ => (),
        }
    }
    order.push("r.position".into());
    // $6 is referenced even with no configured sort, keeping stable parameter types.
    let query = format!(
        "{base} select jsonb_build_object('id',r.id,'created_at',r.created_at,'archived',r.archived_at is not null,'entity_id',r.data->>'entity_id','abm_id',r.data->>'abm_id') from matched r {joins} where $6::jsonb is not null order by {} offset $7 limit $8",
        order.join(",")
    );
    let rows = sqlx::query_scalar(&query)
        .bind(tid)
        .bind(json!(filters))
        .bind(search)
        .bind(ids)
        .bind(archived)
        .bind(json!(sorts))
        .bind(offset.max(0))
        .bind(limit.clamp(1, 10000))
        .fetch_all(db)
        .await?;
    Ok((rows, count))
}
