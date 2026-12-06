use crate::stats::{Day, RawData, Repo, range_end};
use anyhow::{Context, Result, anyhow, bail};
use chrono::NaiveDate;
use serde_json::{Value, json};
use std::process::Command;
use std::time::Duration;

/// Typed GitHub failures that the CLI maps to exit codes (3 and 4).
#[derive(Debug)]
pub enum FetchError {
    NotFound(String),
    RateLimited { reset: Option<i64> },
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::NotFound(login) => write!(f, "GitHub user '{login}' not found"),
            FetchError::RateLimited { .. } => write!(f, "GitHub rate limit exceeded"),
        }
    }
}

impl std::error::Error for FetchError {}

const ENDPOINT: &str = "https://api.github.com/graphql";

const USER_QUERY: &str = "query($login:String!,$from:DateTime!,$to:DateTime!){ user(login:$login){ login name avatarUrl(size:400) contributionsCollection(from:$from,to:$to){ contributionCalendar{ weeks{ contributionDays{ date contributionCount contributionLevel }}}}}}";

const REPOS_QUERY: &str = "query($login:String!,$after:String,$dir:OrderDirection!){ user(login:$login){ repositories(first:100, after:$after, ownerAffiliations:OWNER, isFork:false, privacy:PUBLIC, orderBy:{field:CREATED_AT,direction:$dir}){ totalCount pageInfo{hasNextPage endCursor} nodes{ id stargazerCount languages(first:10, orderBy:{field:SIZE,direction:DESC}){ edges{ size node{name color} }}}}}}";

/// Token order: flag, `GITHUB_TOKEN`, then `gh auth token`.
pub fn resolve_token(flag: Option<String>) -> Result<String> {
    let clean = |t: String| Some(t.trim().to_string()).filter(|t| !t.is_empty());
    if let Some(t) = flag.and_then(clean) {
        return Ok(t);
    }
    if let Some(t) = std::env::var("GITHUB_TOKEN").ok().and_then(clean) {
        return Ok(t);
    }
    if let Ok(out) = Command::new("gh").args(["auth", "token"]).output()
        && out.status.success()
        && let Some(t) = clean(String::from_utf8_lossy(&out.stdout).into_owned())
    {
        return Ok(t);
    }
    bail!("no GitHub token: pass --token, set GITHUB_TOKEN, or run 'gh auth login'")
}

pub fn year_range(year: i32, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let start = NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or(today);
    (start, range_end(year, today))
}

pub fn fetch(login: &str, year: i32, token: &str, today: NaiveDate) -> Result<RawData> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("commit-reel")
        .timeout(Duration::from_secs(20))
        .build()?;
    let (start, end) = year_range(year, today);
    let from = format!("{}T00:00:00Z", start);
    let to = format!("{}T23:59:59Z", end);

    // The repositories only need the login, so they load while the user query runs; the
    // avatar needs the user query's URL and downloads while the repositories finish.
    let cancel = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        let repos = s.spawn(|| {
            repos_from_both_ends(|dir, after| {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    bail!("cancelled");
                }
                let vars = json!({"login": login, "after": after, "dir": dir.as_str()});
                parse_repos_page(&gql(&client, token, REPOS_QUERY, vars)?)
            })
        });
        // A missing user fails both queries; report the user query's error, and stop the
        // repository walk instead of waiting for it.
        let user = gql(&client, token, USER_QUERY, json!({"login": login, "from": from, "to": to}))
            .and_then(|j| parse_user(&j))
            .inspect_err(|_| cancel.store(true, std::sync::atomic::Ordering::Relaxed));
        let (login, name, avatar_url, days) = user?;
        let avatar = avatar_or_empty(download_avatar(&client, &avatar_url));
        let repos = repos
            .join()
            .map_err(|_| anyhow!("repository fetch panicked"))??;
        Ok(RawData {
            login,
            name,
            avatar,
            year,
            today,
            days,
            repos,
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir {
    Asc,
    Desc,
}

impl Dir {
    fn as_str(self) -> &'static str {
        match self {
            Dir::Asc => "ASC",
            Dir::Desc => "DESC",
        }
    }
}

/// One page of repositories: `(id, repo)` pairs, the next cursor, and the total count.
#[derive(Debug)]
pub struct RepoPage {
    pub repos: Vec<(String, Repo)>,
    pub next: Option<String>,
    pub total: usize,
}

/// GitHub cursors only walk forward, and a 100-repo page takes seconds, so page from both
/// ends at once (oldest first and newest first), each end taking about half of
/// `totalCount`. The walk is complete when one end reaches its last page or the two meet
/// (a page holds a repo the other end already fetched); repos are keyed by id, so the
/// overlap counts once. If the halves stop short of each other (the set changed, or the
/// halves end exactly on a page boundary), the oldest-first walk carries on until it meets
/// the other, so the worst case is about the old one-end cost.
fn repos_from_both_ends<F>(page: F) -> Result<Vec<Repo>>
where
    F: Fn(Dir, Option<String>) -> Result<RepoPage> + Sync,
{
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[derive(Default)]
    struct Seen {
        repos: HashMap<String, Repo>,
        asc: HashSet<String>,
        desc: HashSet<String>,
    }
    let seen = Mutex::new(Seen::default());
    // Set once the walk is complete, or once either end fails.
    let stop = AtomicBool::new(false);
    // Walks from `after` until the walk is complete or (with `half`) this end has half of
    // the total. Returns the cursor it stopped at when the walk is not complete.
    let walk = |dir: Dir, mut after: Option<String>, half: bool| -> Result<Option<String>> {
        let mut own = 0;
        while !stop.load(Ordering::Relaxed) {
            let p = page(dir, after.take()).inspect_err(|_| stop.store(true, Ordering::Relaxed))?;
            own += p.repos.len();
            let met = {
                let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
                let Seen { repos, asc, desc } = &mut *seen;
                let (mine, other) = match dir {
                    Dir::Asc => (asc, desc),
                    Dir::Desc => (desc, asc),
                };
                let met = p.repos.iter().any(|(id, _)| other.contains(id));
                for (id, repo) in p.repos {
                    mine.insert(id.clone());
                    repos.insert(id, repo);
                }
                met
            };
            match p.next {
                Some(c) if !met => {
                    if half && own * 2 >= p.total {
                        return Ok(Some(c));
                    }
                    after = Some(c);
                }
                _ => stop.store(true, Ordering::Relaxed),
            }
        }
        Ok(None)
    };
    let asc = std::thread::scope(|s| {
        let desc = s.spawn(|| walk(Dir::Desc, None, true));
        let asc = walk(Dir::Asc, None, true);
        desc.join().map_err(|_| anyhow!("repository fetch panicked"))??;
        asc
    })?;
    if let Some(c) = asc.filter(|_| !stop.load(Ordering::Relaxed)) {
        walk(Dir::Asc, Some(c), false)?;
    }
    Ok(seen.into_inner().unwrap_or_else(|e| e.into_inner()).repos.into_values().collect())
}

fn download_avatar(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>> {
    let resp = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .context("downloading avatar")?;
    Ok(resp.bytes().context("reading avatar")?.to_vec())
}

/// A failed avatar download is not fatal: warn and use an empty avatar (the slides draw
/// a placeholder for it).
fn avatar_or_empty(r: Result<Vec<u8>>) -> Vec<u8> {
    r.unwrap_or_else(|e| {
        eprintln!("warning: {e:#}; using a placeholder avatar");
        Vec::new()
    })
}

/// Tries per GraphQL request. GitHub answers big queries with an occasional 502/503/504
/// connections sometimes fail, so those are retried after 1 s, then 2 s.
const ATTEMPTS: u32 = 3;

fn gql(client: &reqwest::blocking::Client, token: &str, query: &str, vars: Value) -> Result<Value> {
    let body = json!({"query": query, "variables": vars});
    let mut attempt = 1;
    loop {
        match gql_once(client, token, &body) {
            Err(Attempt::Retry(e)) if attempt < ATTEMPTS => {
                eprintln!("warning: {e:#}; retrying");
                std::thread::sleep(Duration::from_secs(1 << (attempt - 1)));
                attempt += 1;
            }
            Err(Attempt::Retry(e) | Attempt::Fatal(e)) => return Err(e),
            Ok(v) => return Ok(v),
        }
    }
}

enum Attempt {
    /// Transient: a 502/503/504 gateway error or a failed connection.
    Retry(anyhow::Error),
    Fatal(anyhow::Error),
}

fn gql_once(client: &reqwest::blocking::Client, token: &str, body: &Value) -> Result<Value, Attempt> {
    let resp = match client
        .post(ENDPOINT)
        .header("Authorization", format!("bearer {token}"))
        .json(body)
        .send()
    {
        Ok(r) => r,
        Err(e) if e.is_connect() => {
            return Err(Attempt::Retry(anyhow!(e).context("contacting GitHub")));
        }
        Err(e) => return Err(Attempt::Fatal(anyhow!(e).context("contacting GitHub"))),
    };
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Attempt::Fatal(anyhow!("GitHub token rejected (401)")));
    }
    if matches!(status.as_u16(), 502..=504) {
        return Err(Attempt::Retry(anyhow!("GitHub returned {status}")));
    }
    if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        let header = |name: &str| resp.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        let limit = Limit {
            remaining: header("x-ratelimit-remaining"),
            reset: header("x-ratelimit-reset"),
            retry_after: header("retry-after"),
        };
        let text = resp.text().unwrap_or_default();
        return Err(Attempt::Fatal(refusal(status.as_u16(), &limit, &text, now_unix())));
    }
    let resp = resp
        .error_for_status()
        .map_err(|e| Attempt::Fatal(anyhow!(e).context("GitHub request failed")))?;
    resp.json().map_err(|e| Attempt::Fatal(anyhow!(e).context("parsing GitHub response")))
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Rate-limit headers from a 403/429 response.
#[derive(Default)]
struct Limit {
    remaining: Option<String>,
    reset: Option<String>,
    retry_after: Option<String>,
}

/// The error for a 403/429. Only a real rate limit (primary: `x-ratelimit-remaining: 0`;
/// secondary: `retry-after` or GitHub's "secondary rate limit" message; or any 429) is a
/// `RateLimited`, which the web service answers with a global cooldown. Any other 403
/// (a token without access, an IP allow list, ...) is a plain error with GitHub's message.
fn refusal(status: u16, limit: &Limit, body: &str, now: i64) -> anyhow::Error {
    let num = |v: &Option<String>| v.as_deref().and_then(|v| v.trim().parse::<i64>().ok());
    let retry_after = num(&limit.retry_after);
    let primary = num(&limit.remaining) == Some(0);
    let secondary = retry_after.is_some() || body.to_ascii_lowercase().contains("secondary rate limit");
    if status == 429 || primary || secondary {
        let reset = retry_after.map(|s| now + s).or(num(&limit.reset));
        return FetchError::RateLimited { reset }.into();
    }
    let msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["message"].as_str().map(str::to_string))
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "no details".into());
    anyhow!("GitHub refused the request ({status}): {msg}")
}

/// Turns a GraphQL `errors` array (or a null user) into a readable error.
fn check_errors(json: &Value) -> Result<&Value> {
    let user = &json["data"]["user"];
    if let Some(errors) = json["errors"].as_array().filter(|e| !e.is_empty()) {
        let msg_of = |e: &Value| e["message"].as_str().unwrap_or("unknown error").to_string();
        if let Some(e) = errors.iter().find(|e| e["type"] == "NOT_FOUND") {
            let m = msg_of(e);
            let login = m
                .split("login of '")
                .nth(1)
                .and_then(|r| r.split('\'').next())
                .unwrap_or("?");
            return Err(FetchError::NotFound(login.to_string()).into());
        }
        if errors.iter().any(|e| e["type"] == "RATE_LIMITED") {
            return Err(FetchError::RateLimited { reset: None }.into());
        }
        let all: Vec<String> = errors.iter().map(msg_of).collect();
        bail!("GitHub API error: {}", all.join("; "));
    }
    if user.is_null() {
        bail!("GitHub response contained no user");
    }
    Ok(user)
}

pub fn parse_user(json: &Value) -> Result<(String, Option<String>, String, Vec<Day>)> {
    let user = check_errors(json)?;
    let login = user["login"].as_str().ok_or_else(|| anyhow!("missing login"))?.to_string();
    let name = user["name"].as_str().filter(|n| !n.is_empty()).map(String::from);
    let avatar = user["avatarUrl"]
        .as_str()
        .ok_or_else(|| anyhow!("missing avatarUrl"))?
        .to_string();
    let weeks = user["contributionsCollection"]["contributionCalendar"]["weeks"]
        .as_array()
        .ok_or_else(|| anyhow!("missing contribution calendar"))?;
    let mut days = Vec::new();
    for w in weeks {
        for d in w["contributionDays"].as_array().into_iter().flatten() {
            let date = d["date"].as_str().ok_or_else(|| anyhow!("missing date"))?;
            let date = NaiveDate::parse_from_str(date, "%Y-%m-%d")
                .with_context(|| format!("bad date '{date}'"))?;
            days.push(Day {
                date,
                count: d["contributionCount"].as_u64().unwrap_or(0) as u32,
                level: level_of(d["contributionLevel"].as_str().unwrap_or("NONE")),
            });
        }
    }
    Ok((login, name, avatar, days))
}

fn level_of(s: &str) -> u8 {
    match s {
        "FIRST_QUARTILE" => 1,
        "SECOND_QUARTILE" => 2,
        "THIRD_QUARTILE" => 3,
        "FOURTH_QUARTILE" => 4,
        _ => 0,
    }
}

pub fn parse_repos_page(json: &Value) -> Result<RepoPage> {
    let user = check_errors(json)?;
    let repos = &user["repositories"];
    let nodes = repos["nodes"]
        .as_array()
        .ok_or_else(|| anyhow!("missing repositories"))?;
    let total = repos["totalCount"]
        .as_u64()
        .ok_or_else(|| anyhow!("missing totalCount"))? as usize;
    let out = nodes
        .iter()
        .map(|n| {
            let id = n["id"]
                .as_str()
                .ok_or_else(|| anyhow!("missing repository id"))?
                .to_string();
            let repo = Repo {
                stars: n["stargazerCount"].as_u64().unwrap_or(0) as u32,
                languages: n["languages"]["edges"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| {
                        let node = &e["node"];
                        Some((
                            node["name"].as_str()?.to_string(),
                            e["size"].as_u64()?,
                            node["color"].as_str().map(String::from),
                        ))
                    })
                    .collect(),
            };
            Ok((id, repo))
        })
        .collect::<Result<_>>()?;
    let next = if repos["pageInfo"]["hasNextPage"].as_bool() == Some(true) {
        repos["pageInfo"]["endCursor"].as_str().map(String::from)
    } else {
        None
    };
    Ok(RepoPage {
        repos: out,
        next,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn parses_user_fixture() {
        let (login, name, url, days) =
            parse_user(&fx(include_str!("../fixtures/graphql_user.json"))).unwrap();
        assert_eq!(login, "octocat");
        assert_eq!(name.as_deref(), Some("The Octocat"));
        assert!(url.starts_with("https://"));
        assert_eq!(days.len(), 5);
        assert_eq!(days[0].level, 0);
        assert_eq!(days[1].level, 2);
        assert_eq!(days[2].level, 4);
        assert_eq!(days[2].count, 9);
    }

    #[test]
    fn avatar_failure_falls_back_to_empty() {
        assert!(avatar_or_empty(Err(anyhow!("boom"))).is_empty());
        assert_eq!(avatar_or_empty(Ok(vec![1, 2])), vec![1, 2]);
    }

    #[test]
    fn paginates_repos() {
        let p1 = parse_repos_page(&fx(include_str!("../fixtures/graphql_repos_p1.json"))).unwrap();
        let p2 = parse_repos_page(&fx(include_str!("../fixtures/graphql_repos_p2.json"))).unwrap();
        assert_eq!(p1.next.as_deref(), Some("CURSOR1"));
        assert_eq!(p2.next, None);
        assert_eq!(p1.total, 3);
        assert_eq!(p1.repos[0].0, "R_1");
        let r1: Vec<Repo> = p1.repos.into_iter().map(|(_, r)| r).collect();
        let r2: Vec<Repo> = p2.repos.into_iter().map(|(_, r)| r).collect();
        assert_eq!(r1.len() + r2.len(), 3);
        assert_eq!(
            r1[0].languages[0],
            ("Rust".to_string(), 900, Some("#dea584".to_string()))
        );
        assert_eq!(r1[0].languages[1].2.as_deref(), Some("#89e051"), "Shell");
        assert_eq!(r2[0].languages[0].2.as_deref(), Some("#00ADD8"), "Go");
        assert_eq!(r2[0].languages[1].2, None, "null colour stays None");
    }

    /// A fake pager: each direction serves its own view of the account (ids, oldest
    /// first) in pages of `size`, reporting that view's length as `totalCount`. Returns
    /// the walk's result and how many pages it requested.
    fn walk_views(asc: Vec<usize>, desc: Vec<usize>, size: usize, fail: Option<Dir>) -> (Result<Vec<Repo>>, usize) {
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let r = repos_from_both_ends(|dir, after: Option<String>| {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if fail == Some(dir) {
                bail!("boom");
            }
            let ids: Vec<usize> = match dir {
                Dir::Asc => asc.clone(),
                Dir::Desc => desc.iter().rev().copied().collect(),
            };
            let start: usize = after.map_or(0, |c| c.parse().unwrap());
            let end = (start + size).min(ids.len());
            let repos = ids[start..end]
                .iter()
                .map(|i| (format!("R_{i}"), Repo { stars: *i as u32, languages: vec![] }))
                .collect();
            Ok(RepoPage { repos, next: (end < ids.len()).then(|| end.to_string()), total: ids.len() })
        });
        (r, calls.into_inner())
    }

    fn walk_fake(n: usize, fail: Option<Dir>) -> (Result<Vec<Repo>>, usize) {
        walk_views((0..n).collect(), (0..n).collect(), 100, fail)
    }

    fn star_ids(r: Vec<Repo>) -> Vec<u32> {
        let mut v: Vec<u32> = r.into_iter().map(|r| r.stars).collect();
        v.sort();
        v
    }

    #[test]
    fn both_ends_collect_every_repo_once() {
        for n in [0, 1, 99, 100, 101, 196, 200, 250, 1132] {
            let (r, calls) = walk_fake(n, None);
            assert_eq!(star_ids(r.unwrap()), (0..n as u32).collect::<Vec<_>>(), "n={n}");
            // Each end walks about half; never more than the one-end page count + 1.
            let pages = n.div_ceil(100).max(1);
            assert!(calls <= pages + 1, "n={n}: {calls} calls for {pages} pages");
        }
        // 196 repos: one page from each end, fetched at the same time.
        assert_eq!(walk_fake(196, None).1, 2);
    }

    #[test]
    fn both_ends_meet_when_the_set_changes_mid_walk() {
        // Repo 0 is deleted between the two ends' requests: the newest-first end reports
        // one repo fewer. Repo 200 stayed public throughout and must not be lost.
        let (r, _) = walk_views((0..=300).collect(), (1..=300).collect(), 100, None);
        let ids = star_ids(r.unwrap());
        assert!((1..=300).all(|i| ids.contains(&i)), "missing repos");
        // A repo is added: the newest-first end reports one more.
        let (r, _) = walk_views((0..200).collect(), (0..=200).collect(), 100, None);
        assert_eq!(star_ids(r.unwrap()), (0..=200).collect::<Vec<_>>());
    }

    #[test]
    fn both_ends_report_a_failed_walk() {
        for dir in [Dir::Asc, Dir::Desc] {
            let (r, _) = walk_fake(500, Some(dir));
            assert!(r.unwrap_err().to_string().contains("boom"));
        }
    }

    #[test]
    fn unknown_user_error() {
        let j = fx(include_str!("../fixtures/graphql_notfound.json"));
        let e = parse_user(&j).unwrap_err().to_string();
        assert!(e.contains("GitHub user 'x' not found"), "{e}");
        let e = parse_user(&j).unwrap_err();
        assert!(matches!(e.downcast_ref::<FetchError>(), Some(FetchError::NotFound(_))));
    }

    #[test]
    fn rate_limited_graphql_error() {
        let j = fx(include_str!("../fixtures/graphql_ratelimited.json"));
        let e = parse_user(&j).unwrap_err();
        assert!(matches!(e.downcast_ref::<FetchError>(), Some(FetchError::RateLimited { .. })));
    }

    fn limit(remaining: Option<&str>, reset: Option<&str>, retry_after: Option<&str>) -> Limit {
        let o = |v: Option<&str>| v.map(String::from);
        Limit { remaining: o(remaining), reset: o(reset), retry_after: o(retry_after) }
    }

    fn reset_of(e: &anyhow::Error) -> Option<Option<i64>> {
        match e.downcast_ref::<FetchError>() {
            Some(FetchError::RateLimited { reset }) => Some(*reset),
            _ => None,
        }
    }

    #[test]
    fn primary_rate_limit_uses_reset_header() {
        let e = refusal(403, &limit(Some("0"), Some("1700000000"), None), "{}", 100);
        assert_eq!(reset_of(&e), Some(Some(1_700_000_000)));
    }

    #[test]
    fn secondary_rate_limit_uses_retry_after() {
        let e = refusal(403, &limit(Some("4000"), Some("1700000000"), Some("60")), "{}", 100);
        assert_eq!(reset_of(&e), Some(Some(160)));
        let body = r#"{"message":"You have exceeded a secondary rate limit."}"#;
        let e = refusal(403, &limit(Some("4000"), None, None), body, 100);
        assert_eq!(reset_of(&e), Some(None));
    }

    #[test]
    fn too_many_requests_is_rate_limited() {
        assert!(reset_of(&refusal(429, &Limit::default(), "", 0)).is_some());
    }

    #[test]
    fn other_forbidden_is_not_rate_limited() {
        let body = r#"{"message":"Resource not accessible by personal access token"}"#;
        let e = refusal(403, &limit(Some("4999"), Some("1700000000"), None), body, 100);
        assert_eq!(reset_of(&e), None, "a plain 403 must not trigger the cooldown");
        assert_eq!(e.to_string(), "GitHub refused the request (403): Resource not accessible by personal access token");
        let e = refusal(403, &Limit::default(), "<html>", 0);
        assert_eq!(e.to_string(), "GitHub refused the request (403): no details");
    }

    #[test]
    fn year_range_clamps_to_today() {
        let t = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let d = |y, m, dd| NaiveDate::from_ymd_opt(y, m, dd).unwrap();
        assert_eq!(year_range(2026, t), (d(2026, 1, 1), d(2026, 12, 6)));
        assert_eq!(year_range(2025, t), (d(2025, 1, 1), d(2025, 12, 31)));
    }
}
