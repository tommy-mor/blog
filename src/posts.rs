use chrono::NaiveDate;
use std::fs;

#[derive(Clone)]
pub struct Post {
    pub title: String,
    pub content: String,
    pub date: NaiveDate,
    pub slug: String,
    pub run_key: String,
    /// Full file text, title line included. The bakers (bake.clj/bake.py)
    /// hash this verbatim; `content` (body after the title line) is only
    /// for display. Hashing `content` instead of `raw` silently mismatches
    /// every digest and hides all runs.
    pub raw: String,
}

impl Post {
    /// Posts written by Claude are marked by a "CLAUDE: " title prefix, which
    /// also puts `claude-` at the front of the slug.
    pub fn by_claude(&self) -> bool {
        self.title.starts_with("CLAUDE: ")
    }

    /// View counts stay under the unprefixed slug these posts first had.
    pub fn hits_key(&self) -> &str {
        if self.by_claude() {
            self.slug.strip_prefix("claude-").unwrap_or(&self.slug)
        } else {
            &self.slug
        }
    }
}

pub fn load() -> Vec<Post> {
    let mut posts: Vec<Post> = fs::read_dir("posts")
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_name()
                .to_str()
                .map_or(false, |n| n.ends_with(".html"))
        })
        .filter_map(|e| {
            let filename = e.file_name().into_string().ok()?;
            let raw = fs::read_to_string(e.path()).ok()?;
            let (title_line, body) = raw.split_once('\n')?;
            let title = title_line.trim().to_string();
            let date_str = filename.split('_').next()?;
            let date = NaiveDate::parse_from_str(date_str, "%Y%m%d").ok()?;
            let slug = slugify(&title);
            Some(Post {
                title,
                content: body.to_string(),
                date,
                run_key: filename.trim_end_matches(".html").to_string(),
                slug,
                raw,
            })
        })
        .collect();

    posts.sort_by(|a, b| b.date.cmp(&a.date));
    posts
}

fn slugify(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
