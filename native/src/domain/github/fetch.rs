use super::*;
use serde_json::json;

const GQL: &str = "
query {
  viewer {
    login
    name
    bio
    avatarUrl
    contributionsCollection {
      contributionCalendar {
        totalContributions
        weeks {
          contributionDays {
            contributionCount
            contributionLevel
            date
          }
        }
      }
    }
    pinnedItems(first: 4, types: [REPOSITORY]) {
      nodes {
        ... on Repository {
          name
          description
          stargazerCount
          primaryLanguage { name color }
        }
      }
    }
    repositories(first: 40, ownerAffiliations: OWNER, isFork: false, orderBy: {field: PUSHED_AT, direction: DESC}) {
      nodes {
        languages(first: 8, orderBy: {field: SIZE, direction: DESC}) {
          edges { size node { name color } }
        }
      }
    }
  }
}
";
pub(crate) async fn fetch_snapshot(token: &str) -> Result<GithubSnapshotDto, String> {
    let client = reqwest::Client::builder()
        .user_agent("desk-opc/0.1")
        .build()
        .map_err(|e| e.to_string())?;

    let body = json!({ "query": GQL });
    let res = client
        .post("https://api.github.com/graphql")
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !res.status().is_success() {
        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        return Err(format!("GitHub HTTP {status}: {text}"));
    }

    let v: serde_json::Value = res.json().await.map_err(|e| e.to_string())?;
    if let Some(errs) = v.get("errors") {
        return Err(format!("GitHub GraphQL: {errs}"));
    }
    let viewer = v
        .pointer("/data/viewer")
        .ok_or_else(|| "missing viewer".to_string())?;

    let login = viewer
        .get("login")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let name = viewer
        .get("name")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&login)
        .to_string();
    let bio = viewer
        .get("bio")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let avatar_url = viewer
        .get("avatarUrl")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    let cal = viewer
        .pointer("/contributionsCollection/contributionCalendar")
        .ok_or_else(|| "missing contribution calendar".to_string())?;
    let year_total = cal
        .get("totalContributions")
        .and_then(|x| x.as_u64())
        .unwrap_or(0) as u32;

    let mut flat_days: Vec<(String, u32)> = Vec::new();
    let mut weeks_raw: Vec<Vec<u8>> = Vec::new();
    let mut cells_raw: Vec<Vec<ContribCellDto>> = Vec::new();
    if let Some(weeks) = cal.get("weeks").and_then(|x| x.as_array()) {
        for w in weeks {
            let days = w
                .get("contributionDays")
                .and_then(|x| x.as_array())
                .map(|a| a.as_slice())
                .unwrap_or(&[]);
            for day in days {
                let count = day
                    .get("contributionCount")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0) as u32;
                let date = day
                    .get("date")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                flat_days.push((date, count));
            }
            cells_raw.push(week_column_cells(days));
            weeks_raw.push(week_column_sunday_top(days));
        }
    }

    let slice_start = weeks_raw.len().saturating_sub(DISPLAY_WEEKS);
    let weeks = weeks_raw[slice_start..].to_vec();
    let contrib_cells: Vec<ContribCellDto> = cells_raw[slice_start..]
        .iter()
        .flat_map(|col| col.iter().cloned())
        .collect();

    let streak = compute_streak(&flat_days);

    let mut pins = Vec::new();
    if let Some(nodes) = viewer
        .pointer("/pinnedItems/nodes")
        .and_then(|x| x.as_array())
    {
        for n in nodes {
            if n.is_null() {
                continue;
            }
            let repo = n
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or("repo")
                .to_string();
            let desc = n
                .get("description")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let stars = n
                .get("stargazerCount")
                .and_then(|x| x.as_u64())
                .unwrap_or(0);
            let lang_name = n
                .pointer("/primaryLanguage/name")
                .and_then(|x| x.as_str())
                .unwrap_or("—");
            let lang_api = n.pointer("/primaryLanguage/color").and_then(|x| x.as_str());
            pins.push(GithubPinDto {
                repo,
                desc,
                lang: lang_color(lang_name, lang_api),
                lang_name: lang_short(lang_name),
                stars: stars.to_string(),
            });
        }
    }

    let mut lang_bytes: std::collections::HashMap<String, (u64, String)> =
        std::collections::HashMap::new();
    if let Some(repos) = viewer
        .pointer("/repositories/nodes")
        .and_then(|x| x.as_array())
    {
        for repo in repos {
            if let Some(edges) = repo.pointer("/languages/edges").and_then(|x| x.as_array()) {
                for e in edges {
                    let size = e.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
                    let name = e
                        .pointer("/node/name")
                        .and_then(|x| x.as_str())
                        .unwrap_or("Other");
                    let color = e
                        .pointer("/node/color")
                        .and_then(|x| x.as_str())
                        .unwrap_or("#8b9cb3");
                    let entry = lang_bytes
                        .entry(name.to_string())
                        .or_insert((0, color.to_string()));
                    entry.0 += size;
                }
            }
        }
    }
    let mut lang_list: Vec<_> = lang_bytes.into_iter().collect();
    lang_list.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
    let top: Vec<_> = lang_list.into_iter().take(4).collect();
    let sum: u64 = top.iter().map(|(_, (s, _))| *s).sum::<u64>().max(1);
    let mut langs = Vec::new();
    let mut assigned = 0u32;
    for (i, (name, (size, color))) in top.iter().enumerate() {
        let pct = if i + 1 == top.len() {
            100u32.saturating_sub(assigned)
        } else {
            ((size * 100) / sum) as u32
        };
        assigned = assigned.saturating_add(pct);
        langs.push(GithubLangDto {
            name: lang_short(name),
            pct,
            color: lang_color(name, Some(color)),
        });
    }

    Ok(GithubSnapshotDto {
        login,
        name,
        bio,
        avatar_url,
        streak,
        year_total,
        weeks,
        contrib_cells,
        pins,
        langs,
        cached: false,
        error: None,
        contrib_layout: CONTRIB_LAYOUT,
    })
}
