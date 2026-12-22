//! The Library's open stacks: every public-domain book on Project
//! Gutenberg, searchable and readable inside Macksie (founder
//! 2026-12-16: "a shit load of more free content from the internet.
//! i want to be able to read them right in the app").
//!
//! The catalogue is Project Gutenberg's own (pg_catalog.csv, about
//! 75,000 books), fetched weekly and searched right here, so search is
//! fast and keeps working offline; "most read" is Gutenberg's daily
//! top hundred. Texts and covers come from gutenberg.org. The Core asks
//! on the reader's behalf, so no page in the app talks to an outside
//! host, and nothing about the reader is sent: plain GETs, no cookies,
//! no account. Books and covers are kept in an on-disk cache, so a
//! book opens instantly the second time and still opens offline.

use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CATALOG_CSV: &str = "https://www.gutenberg.org/cache/epub/feeds/pg_catalog.csv";
const TOP_LIST: &str = "https://www.gutenberg.org/browse/scores/top";
/// The catalogue is refetched after a week; the top list after a day.
const CATALOG_TTL: u64 = 7 * 86_400;
const TOP_TTL: u64 = 86_400;
const MAX_CATALOG_BYTES: usize = 64 * 1024 * 1024;
/// A book bigger than this is refused rather than held in memory.
const MAX_TEXT_BYTES: usize = 12 * 1024 * 1024;
const MAX_COVER_BYTES: usize = 2 * 1024 * 1024;
const PAGE_SIZE: usize = 36;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BookCard {
    pub id: u64,
    pub title: String,
    pub authors: Vec<String>,
    pub subjects: Vec<String>,
    pub languages: Vec<String>,
    pub downloads: u64,
    pub has_cover: bool,
    pub readable: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct BookPage {
    pub count: u64,
    pub page: u32,
    pub has_next: bool,
    pub books: Vec<BookCard>,
}

/// One catalogue row, with lowercase haystacks for searching.
#[derive(Clone, Debug)]
struct Row {
    card: BookCard,
    words: String,
    shelves: String,
}

#[derive(Default)]
struct Catalog {
    loaded_at: u64,
    rows: Arc<Vec<Row>>,
    top: Vec<u64>,
    top_at: u64,
}

pub struct OpenStacks {
    client: reqwest::Client,
    cache_dir: PathBuf,
    catalog: Mutex<Catalog>,
    loading: tokio::sync::Mutex<()>,
}

impl Default for OpenStacks {
    fn default() -> Self {
        Self::new(default_cache_dir())
    }
}

fn default_cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir).join("macksie").join("books");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".cache")
            .join("macksie")
            .join("books");
    }
    std::env::temp_dir().join("macksie-books")
}

/// Split CSV text into records: commas, double-quoted fields, doubled
/// quotes, and newlines inside quotes (Gutenberg titles carry them).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ',' => record.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}

/// "Carroll, Lewis, 1832-1898" reads as "Lewis Carroll".
pub fn tidy_author(name: &str) -> String {
    let parts: Vec<&str> = name
        .split(", ")
        .filter(|p| {
            !p.chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit() || c == '-')
        })
        .map(|p| p.split(" [").next().unwrap_or(p).trim())
        .collect();
    match parts.as_slice() {
        [last, first, ..] => format!("{first} {last}"),
        [only] => (*only).to_string(),
        [] => name.to_string(),
    }
}

fn rows_from_csv(text: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for record in parse_csv(text).into_iter().skip(1) {
        if record.len() < 9 || record[1] != "Text" {
            continue;
        }
        let Ok(id) = record[0].trim().parse::<u64>() else {
            continue;
        };
        let title = record[3].replace('\n', " — ").trim().to_string();
        let authors: Vec<String> = record[5]
            .split("; ")
            .filter(|a| !a.trim().is_empty())
            .map(tidy_author)
            .collect();
        let subjects: Vec<String> = record[6]
            .split("; ")
            .filter(|s| !s.trim().is_empty())
            .take(4)
            .map(str::to_string)
            .collect();
        let languages: Vec<String> = record[4].split("; ").map(str::to_string).collect();
        let words = format!("{} {}", title, authors.join(" ")).to_lowercase();
        let shelves = format!("{} {}", record[6], record[8]).to_lowercase();
        rows.push(Row {
            card: BookCard {
                id,
                title,
                authors,
                subjects,
                languages,
                downloads: 0,
                has_cover: true,
                readable: true,
            },
            words,
            shelves,
        });
    }
    rows
}

/// Book ids in Gutenberg's "Top 100 EBooks yesterday" list, in order.
pub fn top_ids(html: &str) -> Vec<u64> {
    let start = html.find("Top 100 EBooks yesterday").unwrap_or(0);
    let section = &html[start..];
    let end = section
        .get(1..)
        .and_then(|rest| rest.find("<h2"))
        .map(|e| e + 1)
        .unwrap_or(section.len());
    let mut ids = Vec::new();
    for piece in section[..end].split("href=\"/ebooks/").skip(1) {
        let digits: String = piece.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(id) = digits.parse::<u64>()
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids
}

/// The search itself, pure so it is tested: every word must appear in
/// the title or authors; a topic must appear in the subjects or
/// shelves; a language narrows; title matches rank first.
fn find(
    rows: &[Row],
    top: &[u64],
    words: &str,
    topic: &str,
    language: &str,
    page: u32,
) -> BookPage {
    let page = page.max(1);
    let terms: Vec<String> = words
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let topic = topic.trim().to_lowercase();
    let language = language.trim().to_lowercase();
    let lang_ok =
        |row: &Row| language.is_empty() || row.card.languages.iter().any(|l| *l == language);
    let mut hits: Vec<&Row> = if terms.is_empty() && topic.is_empty() {
        // Most read: the top list, in its own order.
        top.iter()
            .filter_map(|id| rows.iter().find(|r| r.card.id == *id))
            .filter(|r| lang_ok(r))
            .collect()
    } else {
        rows.iter()
            .filter(|r| lang_ok(r))
            .filter(|r| terms.iter().all(|t| r.words.contains(t.as_str())))
            .filter(|r| topic.is_empty() || r.shelves.contains(topic.as_str()))
            .collect()
    };
    if let Some(first) = terms.first() {
        hits.sort_by_key(|r| {
            let in_title = r.card.title.to_lowercase().contains(first.as_str());
            (!in_title, !top.contains(&r.card.id), r.card.id)
        });
    } else if !topic.is_empty() {
        hits.sort_by_key(|r| (!top.contains(&r.card.id), r.card.id));
    }
    let count = hits.len();
    let from = (page as usize - 1) * PAGE_SIZE;
    let books = hits
        .into_iter()
        .skip(from)
        .take(PAGE_SIZE)
        .map(|r| r.card.clone())
        .collect();
    BookPage {
        count: count as u64,
        page,
        has_next: from + PAGE_SIZE < count,
        books,
    }
}

/// Cut Project Gutenberg's licence header and footer from a text,
/// keeping the book itself. Pure, so it is tested.
pub fn strip_gutenberg_frame(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let start = text
        .find("*** START OF")
        .and_then(|at| text[at..].find('\n').map(|nl| at + nl + 1))
        .unwrap_or(0);
    let end = text[start..]
        .find("*** END OF")
        .map(|at| start + at)
        .unwrap_or(text.len());
    text[start..end].trim().to_string()
}

fn file_age(path: &std::path::Path, now: u64) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let at = modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(now.saturating_sub(at))
}

impl OpenStacks {
    pub fn new(cache_dir: PathBuf) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .user_agent("Macksie-Library/1.0")
            .build()
            .unwrap_or_default();
        Self {
            client,
            cache_dir,
            catalog: Mutex::new(Catalog::default()),
            loading: tokio::sync::Mutex::new(()),
        }
    }

    async fn fetch_bytes(&self, url: &str, cap: usize) -> Result<Vec<u8>, String> {
        let bytes = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|_| {
                "Project Gutenberg could not be reached. Try again in a moment.".to_string()
            })?
            .error_for_status()
            .map_err(|_| "Project Gutenberg did not answer. Try again in a moment.".to_string())?
            .bytes()
            .await
            .map_err(|_| "The answer arrived broken. Try again.".to_string())?;
        if bytes.len() > cap {
            return Err("That is too large to keep here.".to_string());
        }
        Ok(bytes.to_vec())
    }

    /// A cached file if it is young enough, else the network (saved),
    /// else an old copy: offline, an old answer beats none.
    async fn cached_or_fetched(
        &self,
        name: &str,
        url: &str,
        ttl: u64,
        cap: usize,
        now: u64,
    ) -> Option<String> {
        let path = self.cache_dir.join(name);
        if file_age(&path, now).is_some_and(|age| age < ttl)
            && let Ok(text) = tokio::fs::read_to_string(&path).await
        {
            return Some(text);
        }
        match self.fetch_bytes(url, cap).await {
            Ok(bytes) => {
                let _ = tokio::fs::create_dir_all(&self.cache_dir).await;
                let _ = tokio::fs::write(&path, &bytes).await;
                Some(String::from_utf8_lossy(&bytes).into_owned())
            }
            Err(_) => tokio::fs::read_to_string(&path).await.ok(),
        }
    }

    /// Make sure the catalogue and the top list stand in memory.
    async fn ensure(&self, now: u64) -> Result<(Arc<Vec<Row>>, Vec<u64>), String> {
        let snapshot = |c: &Catalog| (c.rows.clone(), c.top.clone());
        {
            let c = self.catalog.lock().map_err(|_| "busy")?;
            if !c.rows.is_empty()
                && now.saturating_sub(c.loaded_at) < CATALOG_TTL
                && now.saturating_sub(c.top_at) < TOP_TTL
            {
                return Ok(snapshot(&c));
            }
        }
        let _one_at_a_time = self.loading.lock().await;
        let (need_rows, need_top) = {
            let c = self.catalog.lock().map_err(|_| "busy")?;
            (
                c.rows.is_empty() || now.saturating_sub(c.loaded_at) >= CATALOG_TTL,
                now.saturating_sub(c.top_at) >= TOP_TTL,
            )
        };
        if need_rows {
            if let Some(text) = self
                .cached_or_fetched(
                    "pg_catalog.csv",
                    CATALOG_CSV,
                    CATALOG_TTL,
                    MAX_CATALOG_BYTES,
                    now,
                )
                .await
            {
                let rows = tokio::task::spawn_blocking(move || rows_from_csv(&text))
                    .await
                    .map_err(|_| "The catalogue could not be read.".to_string())?;
                let mut c = self.catalog.lock().map_err(|_| "busy")?;
                c.rows = Arc::new(rows);
                c.loaded_at = now;
            }
        }
        if need_top {
            let html = self
                .cached_or_fetched("top.html", TOP_LIST, TOP_TTL, 4 * 1024 * 1024, now)
                .await;
            let mut c = self.catalog.lock().map_err(|_| "busy")?;
            if let Some(html) = html {
                c.top = top_ids(&html);
            }
            c.top_at = now;
        }
        let c = self.catalog.lock().map_err(|_| "busy")?;
        if c.rows.is_empty() {
            return Err(
                "The Library's catalogue could not be fetched. Try again in a moment.".to_string(),
            );
        }
        Ok(snapshot(&c))
    }

    /// One page of the catalogue: words to search (title or author),
    /// an optional topic, an optional language.
    pub async fn search(
        &self,
        words: &str,
        topic: &str,
        language: &str,
        page: u32,
        now: u64,
    ) -> Result<BookPage, String> {
        let (rows, top) = self.ensure(now).await?;
        let words: String = words.chars().take(120).collect();
        let topic: String = topic.chars().take(60).collect();
        let language: String = language.chars().take(8).collect();
        tokio::task::spawn_blocking(move || find(&rows, &top, &words, &topic, &language, page))
            .await
            .map_err(|_| "The search could not finish.".to_string())
    }

    /// The book's own words, frame cut, from the cache or Gutenberg.
    pub async fn text(&self, id: u64) -> Result<String, String> {
        let path = self.cache_dir.join(format!("{id}.txt"));
        if let Ok(text) = tokio::fs::read_to_string(&path).await {
            return Ok(text);
        }
        let first = format!("https://www.gutenberg.org/cache/epub/{id}/pg{id}.txt");
        let second = format!("https://www.gutenberg.org/ebooks/{id}.txt.utf-8");
        let bytes = match self.fetch_bytes(&first, MAX_TEXT_BYTES).await {
            Ok(bytes) => bytes,
            Err(_) => self
                .fetch_bytes(&second, MAX_TEXT_BYTES)
                .await
                .map_err(|_| {
                    "This book could not be fetched. Try again in a moment.".to_string()
                })?,
        };
        let text = strip_gutenberg_frame(&String::from_utf8_lossy(&bytes));
        if tokio::fs::create_dir_all(&self.cache_dir).await.is_ok() {
            let _ = tokio::fs::write(&path, &text).await;
        }
        Ok(text)
    }

    /// The cover picture (JPEG), cached beside the text.
    pub async fn cover(&self, id: u64) -> Result<Vec<u8>, String> {
        let path = self.cache_dir.join(format!("{id}.jpg"));
        if let Ok(bytes) = tokio::fs::read(&path).await {
            return Ok(bytes);
        }
        let url = format!("https://www.gutenberg.org/cache/epub/{id}/pg{id}.cover.medium.jpg");
        let bytes = self
            .fetch_bytes(&url, MAX_COVER_BYTES)
            .await
            .map_err(|_| "no cover".to_string())?;
        if !bytes.starts_with(&[0xFF, 0xD8]) {
            return Err("no cover".to_string());
        }
        if tokio::fs::create_dir_all(&self.cache_dir).await.is_ok() {
            let _ = tokio::fs::write(&path, &bytes).await;
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Text#,Type,Issued,Title,Language,Authors,Subjects,LoCC,Bookshelves\n\
11,Text,2008-06-27,Alice's Adventures in Wonderland,en,\"Carroll, Lewis, 1832-1898\",\"Fantasy fiction; Wonderland\",PR,\"Children's Literature; Category: Novels\"\n\
1342,Text,1998-06-01,Pride and Prejudice,en,\"Austen, Jane, 1775-1817\",Love stories; Courtship -- Fiction,PR,Best Books Ever Listings\n\
2,Text,1972-12-01,\"The United States Bill of Rights\nThe Ten Original Amendments\",en,United States,Civil rights,JK,Politics\n\
9,Sound,2000-01-01,A Recording,en,Nobody,,,\n\
17,Text,2000-01-01,Le Livre,fr,\"Hugo, Victor, 1802-1885\",Romance,PQ,\n";

    #[test]
    fn the_catalogue_reads_books_only_with_tidy_authors() {
        let rows = rows_from_csv(SAMPLE);
        assert_eq!(rows.len(), 4, "the sound recording is not a book");
        let alice = rows.iter().find(|r| r.card.id == 11).expect("alice");
        assert_eq!(alice.card.authors, vec!["Lewis Carroll".to_string()]);
        let bill = rows.iter().find(|r| r.card.id == 2).expect("bill");
        assert!(
            bill.card.title.contains(" — "),
            "a title's second line is joined: {}",
            bill.card.title
        );
    }

    #[test]
    fn search_needs_every_word_and_topics_read_the_shelves() {
        let rows = rows_from_csv(SAMPLE);
        let hit = find(&rows, &[], "austen pride", "", "", 1);
        assert_eq!(
            hit.books.iter().map(|b| b.id).collect::<Vec<_>>(),
            vec![1342]
        );
        assert_eq!(find(&rows, &[], "austen alice", "", "", 1).count, 0);
        let kids = find(&rows, &[], "", "children", "", 1);
        assert_eq!(
            kids.books.iter().map(|b| b.id).collect::<Vec<_>>(),
            vec![11]
        );
        let french = find(&rows, &[], "", "romance", "fr", 1);
        assert_eq!(
            french.books.iter().map(|b| b.id).collect::<Vec<_>>(),
            vec![17]
        );
    }

    #[test]
    fn most_read_follows_the_top_list() {
        let rows = rows_from_csv(SAMPLE);
        let top = find(&rows, &[1342, 11, 999], "", "", "", 1);
        assert_eq!(
            top.books.iter().map(|b| b.id).collect::<Vec<_>>(),
            vec![1342, 11]
        );
        assert!(!top.has_next);
    }

    #[test]
    fn the_top_list_is_read_from_its_own_section() {
        let html = r#"<h2>Top 100 EBooks yesterday</h2><ol><li><a href="/ebooks/1342">P</a></li><li><a href="/ebooks/11">A</a></li></ol><h2>Top 100 Authors</h2><a href="/ebooks/author/68">x</a>"#;
        assert_eq!(top_ids(html), vec![1342, 11]);
    }

    #[test]
    fn the_gutenberg_frame_is_cut_and_the_book_kept() {
        let raw = "The Project Gutenberg eBook\r\nlicence words\r\n*** START OF THE PROJECT GUTENBERG EBOOK ALICE ***\r\n\r\nCHAPTER I.\r\nDown the Rabbit-Hole\r\n*** END OF THE PROJECT GUTENBERG EBOOK ALICE ***\r\nmore licence";
        assert_eq!(
            strip_gutenberg_frame(raw),
            "CHAPTER I.\nDown the Rabbit-Hole"
        );
        assert_eq!(strip_gutenberg_frame("just words"), "just words");
    }

    #[test]
    fn authors_read_first_name_first() {
        assert_eq!(tidy_author("Austen, Jane, 1775-1817"), "Jane Austen");
        assert_eq!(tidy_author("Homer"), "Homer");
        assert_eq!(tidy_author("United States"), "United States");
    }

    #[test]
    fn quoted_csv_fields_keep_commas_quotes_and_newlines() {
        let rec = parse_csv("a,\"b, c\",\"say \"\"hi\"\"\",\"two\nlines\"\nx,y\n");
        assert_eq!(rec[0], vec!["a", "b, c", "say \"hi\"", "two\nlines"]);
        assert_eq!(rec[1], vec!["x", "y"]);
    }
}
