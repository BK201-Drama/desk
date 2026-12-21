use super::*;

pub(crate) fn level_to_u8(level: &str) -> u8 {
    match level {
        "NONE" => 0,
        "FIRST_QUARTILE" => 1,
        "SECOND_QUARTILE" => 2,
        "THIRD_QUARTILE" => 3,
        "FOURTH_QUARTILE" => 4,
        _ => 0,
    }
}

/// 0 = Sunday .. 6 = Saturday (matches GitHub week objects).
pub(crate) fn weekday_sun0(y: i32, m: u32, d: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = y;
    if m < 3 {
        y -= 1;
    }
    (y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d as i32).rem_euclid(7) as u32
}

/// Grid row for a date: 0 = Sunday (top) .. 6 = Saturday (bottom), same as GitHub.
pub(crate) fn sunday_top_row(ymd: &str) -> Option<usize> {
    let parts: Vec<_> = ymd.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    let d: u32 = parts[2].parse().ok()?;
    Some(weekday_sun0(y, m, d) as usize)
}

pub(crate) fn week_column_sunday_top(days: &[serde_json::Value]) -> Vec<u8> {
    week_column_cells(days)
        .into_iter()
        .map(|c| c.level)
        .collect()
}

pub(crate) fn week_column_cells(days: &[serde_json::Value]) -> Vec<ContribCellDto> {
    let mut col = vec![ContribCellDto::default(); 7];
    for day in days {
        let date = day.get("date").and_then(|x| x.as_str()).unwrap_or("");
        let Some(row) = sunday_top_row(date) else {
            continue;
        };
        let count = day
            .get("contributionCount")
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as u32;
        let level = level_to_u8(
            day.get("contributionLevel")
                .and_then(|x| x.as_str())
                .unwrap_or("NONE"),
        );
        col[row] = ContribCellDto {
            date: date.to_string(),
            count,
            level,
        };
    }
    col
}

pub(crate) fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Contribution wall columns shown in the UI (most recent weeks, oldest → newest).
pub(crate) const DISPLAY_WEEKS: usize = 40;
/// Bump when grid encoding changes (invalidates old github-cache.json).
pub(crate) const CONTRIB_LAYOUT: u32 = 4;

pub(crate) fn prev_day(ymd: &str) -> String {
    let parts: Vec<_> = ymd.split('-').collect();
    if parts.len() != 3 {
        return ymd.to_string();
    }
    let y: i32 = parts[0].parse().unwrap_or(1970);
    let m: u32 = parts[1].parse().unwrap_or(1);
    let d: u32 = parts[2].parse().unwrap_or(1);
    let (ny, nm, nd) = if d > 1 {
        (y, m, d - 1)
    } else if m > 1 {
        let pm = m - 1;
        (y, pm, days_in_month(y, pm))
    } else {
        (y - 1, 12, 31)
    };
    format!("{ny:04}-{nm:02}-{nd:02}")
}

/// Consecutive days with contributions, ending today (or yesterday if today is empty).
pub(crate) fn compute_streak(days: &[(String, u32)]) -> u32 {
    if days.is_empty() {
        return 0;
    }
    let mut idx = days.len() - 1;
    if days[idx].1 == 0 {
        if idx == 0 {
            return 0;
        }
        idx -= 1;
        if days[idx].1 == 0 {
            return 0;
        }
    }
    let mut streak = 1u32;
    let mut expect = prev_day(&days[idx].0);
    while idx > 0 {
        idx -= 1;
        let (date, count) = &days[idx];
        if date != &expect || *count == 0 {
            break;
        }
        streak += 1;
        expect = prev_day(date);
    }
    streak
}

pub(crate) fn lang_short(name: &str) -> String {
    match name {
        "TypeScript" => "TS".into(),
        "JavaScript" => "JS".into(),
        "Python" => "Py".into(),
        "Rust" => "Rust".into(),
        "Go" => "Go".into(),
        "C++" => "C++".into(),
        "C#" => "C#".into(),
        other => {
            if other.len() <= 6 {
                other.into()
            } else {
                format!("{}…", &other[..5])
            }
        }
    }
}

pub(crate) fn lang_color(name: &str, api: Option<&str>) -> String {
    match name {
        "TypeScript" => "var(--lang-ts)".into(),
        "JavaScript" => "var(--lang-js)".into(),
        "Python" => "var(--lang-py)".into(),
        "Rust" => "var(--lang-rs)".into(),
        _ => api
            .filter(|c| !c.is_empty())
            .unwrap_or("#8b9cb3")
            .to_string(),
    }
}
