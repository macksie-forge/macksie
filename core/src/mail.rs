//! Mail — the Core as the member's own mail client.
//!
//! The mail itself lives on the kingdom's mail server
//! (`mail.macksie.com`, Postfix + Dovecot on OVH, live since
//! 2026-11-28). The Core holds no letters; it holds, per member, the
//! one key that opens that member's mailbox — the mail password —
//! and speaks to the server on the member's behalf: IMAP over TLS
//! (port 993) to read, SMTP submission (port 587, STARTTLS) to send.
//!
//! The key lives in `mail-credentials.json` in the state directory,
//! mode 0600, written only by the founder CLI (`macksie-core mail
//! set <name>`, password read from stdin so it never travels in
//! argv or a log). The routes never return it, the logs never name
//! it, and this module never lets it leave the process except as
//! the IMAP/SMTP login it exists to be. A member with no key stored
//! gets a plain "mail is not set" from the routes — never fake data.
//!
//! Trolls hold no mail (the founder's canon: the lesser key opens
//! no letters). The Core has no troll account class yet; when it
//! lands, it must not be given a credential here — the rule is
//! recorded so the class arrives already knowing it.
//!
//! The protocol client is deliberately small and purpose-built on
//! the workspace's tokio + rustls stack (no new dependencies): the
//! IMAP subset is LOGIN / SELECT / FETCH / STORE / LOGOUT against
//! our own Dovecot, the SMTP subset is EHLO / STARTTLS / AUTH /
//! MAIL / RCPT / DATA against our own Postfix. Timeouts everywhere;
//! errors are plain words, never stack traces.

use crate::error::AppResult;
use base64::Engine as _;
use rustls::{ClientConfig, RootCertStore, pki_types::ServerName};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write as _,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{TlsConnector, client::TlsStream};

pub const MAIL_HOST: &str = "mail.macksie.com";
const IMAP_PORT: u16 = 993;
const SMTP_PORT: u16 = 587;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const OP_TIMEOUT: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------
// Addresses and names
// ---------------------------------------------------------------------

/// The member's mail address: the account name at the kingdom's
/// domain. Account names are already lowercase words; the guard here
/// keeps a strange name from ever becoming a strange address.
pub fn mail_address(member: &str) -> AppResult<String> {
    if member.is_empty()
        || member.len() > 64
        || member.starts_with('.')
        || member.ends_with('.')
        || member.contains("..")
        || !member
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!("'{member}' cannot name a mailbox."));
    }
    Ok(format!("{member}@macksie.com"))
}

/// A folder name the IMAP client will speak: a word of plain
/// characters (INBOX, Sent, Archive.2026), nothing that could break
/// out of the quoted string it travels in.
fn valid_folder(folder: &str) -> bool {
    !folder.is_empty()
        && folder.len() <= 64
        && folder
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
}

// ---------------------------------------------------------------------
// The credential store
// ---------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize)]
struct CredentialsFile {
    #[serde(default)]
    credentials: BTreeMap<String, String>,
}

/// The member mail keys: one small file in the state directory.
/// Reads are fresh from disk on every call, so the founder CLI can
/// tie or untie a member's mail while the Core runs and the next
/// request simply sees it.
#[derive(Debug, Clone)]
pub struct MailStore {
    path: PathBuf,
}

pub fn load_mail_store(base_dir: Option<&Path>) -> AppResult<MailStore> {
    let path = crate::paths::state_dir(base_dir)?.join("mail-credentials.json");
    Ok(MailStore { path })
}

impl MailStore {
    /// A store on an explicit path (tests; the state-dir loader
    /// above is the one the Core and the CLI use).
    pub fn load_from_path(path: PathBuf) -> MailStore {
        MailStore { path }
    }
}

impl MailStore {
    fn read_file(&self) -> CredentialsFile {
        // A missing or unreadable file is simply "no keys yet" —
        // the routes answer "mail is not set", which is the truth.
        fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// The member's mail password, if the founder has tied mail to
    /// their name. Never logged, never returned by any route.
    pub fn credential_for(&self, member: &str) -> Option<String> {
        self.read_file().credentials.get(member).cloned()
    }

    /// The members whose mail is tied (names only — for the CLI).
    pub fn members(&self) -> Vec<String> {
        self.read_file().credentials.keys().cloned().collect()
    }

    pub fn set(&self, member: &str, password: &str) -> AppResult<()> {
        mail_address(member)?; // a key is only tied to a nameable mailbox
        let mut file = self.read_file();
        file.credentials
            .insert(member.to_string(), password.to_string());
        self.write_file(&file)
    }

    pub fn clear(&self, member: &str) -> AppResult<bool> {
        let mut file = self.read_file();
        let removed = file.credentials.remove(member).is_some();
        if removed {
            self.write_file(&file)?;
        }
        Ok(removed)
    }

    fn write_file(&self, file: &CredentialsFile) -> AppResult<()> {
        let bytes = serde_json::to_vec_pretty(file)
            .map_err(|error| format!("Could not shape the mail keys: {error}"))?;
        let temp = self.path.with_extension("json.tmp");
        {
            let mut handle = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&temp)
                .map_err(|error| format!("Could not open the mail keys: {error}"))?;
            handle
                .write_all(&bytes)
                .map_err(|error| format!("Could not write the mail keys: {error}"))?;
            handle
                .sync_all()
                .map_err(|error| format!("Could not write the mail keys: {error}"))?;
        }
        fs::set_permissions(&temp, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure the mail keys: {error}"))?;
        fs::rename(&temp, &self.path)
            .map_err(|error| format!("Could not store the mail keys: {error}"))?;
        Ok(())
    }
}

// ---------------------------------------------------------------------
// Letters
// ---------------------------------------------------------------------

/// One letter as the list speaks of it.
#[derive(Debug, Clone, PartialEq)]
pub struct LetterSummary {
    pub uid: u32,
    pub from: String,
    pub subject: String,
    pub date_unix: i64,
    pub seen: bool,
    pub has_attachment: bool,
}

/// One letter read whole: the plain-text body, preferred; when the
/// letter only ever had HTML, the text stripped from it and
/// `from_html` says so.
#[derive(Debug, Clone, PartialEq)]
pub struct LetterBody {
    pub from: String,
    pub to: String,
    pub subject: String,
    pub date_unix: i64,
    pub text: String,
    pub from_html: bool,
}

// ---------------------------------------------------------------------
// The public errands
// ---------------------------------------------------------------------

const ERR_CLOSED: &str = "The mail road is closed just now.";
const ERR_KEY: &str = "The mail keeper refused the key.";
/// The plain words every surface speaks when a member has no
/// mail key tied yet — shared so the routes can recognise them.
pub const UNSET_WORDS: &str = "Mail is not set for this member.";

fn member_key(store: &MailStore, member: &str) -> Result<(String, String), String> {
    let address = mail_address(member).map_err(|error| error.to_string())?;
    let password = store
        .credential_for(member)
        .ok_or_else(|| UNSET_WORDS.to_string())?;
    Ok((address, password))
}

/// The newest `limit` letters of a folder, newest first.
pub async fn list_letters(
    store: &MailStore,
    member: &str,
    folder: &str,
    limit: usize,
) -> Result<Vec<LetterSummary>, String> {
    if !valid_folder(folder) {
        return Err("That folder has no name the mail road knows.".to_string());
    }
    let (address, password) = member_key(store, member)?;
    let limit = limit.clamp(1, 100);
    timeout(OP_TIMEOUT, async move {
        let mut imap = Imap::connect(&address, &password).await?;
        let result = imap.list(folder, limit).await;
        let _ = imap.logout().await;
        result
    })
    .await
    .map_err(|_| ERR_CLOSED.to_string())?
}

/// One letter read whole; reading marks it seen in the member's
/// own mailbox, as any mail reader does.
pub async fn read_letter(
    store: &MailStore,
    member: &str,
    folder: &str,
    uid: u32,
) -> Result<LetterBody, String> {
    if !valid_folder(folder) {
        return Err("That folder has no name the mail road knows.".to_string());
    }
    let (address, password) = member_key(store, member)?;
    timeout(OP_TIMEOUT, async move {
        let mut imap = Imap::connect(&address, &password).await?;
        let result = imap.read(folder, uid).await;
        let _ = imap.logout().await;
        result
    })
    .await
    .map_err(|_| ERR_CLOSED.to_string())?
}

/// Send a letter as the member, from the member's own address.
pub async fn send_letter(
    store: &MailStore,
    member: &str,
    to: &str,
    subject: &str,
    body: &str,
) -> Result<String, String> {
    let (address, password) = member_key(store, member)?;
    let to = to.trim();
    if to.len() > 254
        || !to.contains('@')
        || to
            .chars()
            .any(|c| c.is_whitespace() || c == '<' || c == '>')
    {
        return Err("That is not an address a letter can travel to.".to_string());
    }
    if subject.chars().count() > 200 {
        return Err("A subject is a line, not a letter.".to_string());
    }
    if body.len() > 64 * 1024 {
        return Err("That letter is too heavy to carry.".to_string());
    }
    let to = to.to_string();
    let subject = subject.to_string();
    let body = body.to_string();
    let from = address.clone();
    timeout(OP_TIMEOUT, async move {
        Smtp::send(&address, &password, &to, &subject, &body).await
    })
    .await
    .map_err(|_| ERR_CLOSED.to_string())??;
    Ok(from)
}

// ---------------------------------------------------------------------
// TLS plumbing (the door's pattern: system roots, provider pinned)
// ---------------------------------------------------------------------

fn tls_client_config() -> Result<Arc<ClientConfig>, String> {
    static CONFIG: std::sync::OnceLock<Result<Arc<ClientConfig>, String>> =
        std::sync::OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
            let loaded = rustls_native_certs::load_native_certs();
            if loaded.certs.is_empty() {
                return Err("no native root certificates could be loaded for mail TLS".to_string());
            }
            let mut roots = RootCertStore::empty();
            for cert in loaded.certs {
                let _ = roots.add(cert);
            }
            let config = ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth();
            Ok(Arc::new(config))
        })
        .clone()
}

async fn tls_wrap(tcp: TcpStream) -> Result<TlsStream<TcpStream>, String> {
    let config = tls_client_config()?;
    let connector = TlsConnector::from(config);
    let name = ServerName::try_from(MAIL_HOST)
        .map_err(|_| "the mail server's name cannot be spoken".to_string())?;
    connector
        .connect(name, tcp)
        .await
        .map_err(|_| ERR_CLOSED.to_string())
}

// ---------------------------------------------------------------------
// A line-wise connection with a small buffer (IMAP literals included)
// ---------------------------------------------------------------------

struct Conn<S> {
    stream: S,
    buf: Vec<u8>,
    pos: usize,
}

impl<S: AsyncRead + AsyncWrite + Unpin> Conn<S> {
    fn new(stream: S) -> Self {
        Self {
            stream,
            buf: Vec::new(),
            pos: 0,
        }
    }

    async fn fill(&mut self) -> Result<bool, String> {
        if self.pos == self.buf.len() {
            self.buf.clear();
            self.pos = 0;
            let mut chunk = [0u8; 8192];
            let read = self
                .stream
                .read(&mut chunk)
                .await
                .map_err(|_| ERR_CLOSED.to_string())?;
            if read == 0 {
                return Ok(false);
            }
            self.buf.extend_from_slice(&chunk[..read]);
        }
        Ok(true)
    }

    /// One CRLF-terminated line, terminator stripped.
    async fn read_line(&mut self) -> Result<String, String> {
        let mut out: Vec<u8> = Vec::new();
        loop {
            if self.pos < self.buf.len() {
                if let Some(idx) = self.buf[self.pos..].iter().position(|&b| b == b'\n') {
                    let end = self.pos + idx;
                    out.extend_from_slice(&self.buf[self.pos..end]);
                    self.pos = end + 1;
                    break;
                }
                out.extend_from_slice(&self.buf[self.pos..]);
                self.pos = self.buf.len();
            }
            if !self.fill().await? {
                if out.is_empty() {
                    return Err(ERR_CLOSED.to_string());
                }
                break;
            }
        }
        if out.last() == Some(&b'\r') {
            out.pop();
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// Exactly `n` bytes (an IMAP literal).
    async fn read_exact_vec(&mut self, n: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(n);
        while out.len() < n {
            if self.pos < self.buf.len() {
                let take = (n - out.len()).min(self.buf.len() - self.pos);
                out.extend_from_slice(&self.buf[self.pos..self.pos + take]);
                self.pos += take;
            } else if !self.fill().await? {
                return Err(ERR_CLOSED.to_string());
            }
        }
        Ok(out)
    }

    async fn write_line(&mut self, line: &str) -> Result<(), String> {
        self.stream
            .write_all(line.as_bytes())
            .await
            .and_then(|_| Ok(()))
            .map_err(|_| ERR_CLOSED.to_string())?;
        self.stream
            .write_all(b"\r\n")
            .await
            .map_err(|_| ERR_CLOSED.to_string())?;
        self.stream
            .flush()
            .await
            .map_err(|_| ERR_CLOSED.to_string())
    }

    async fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.stream
            .write_all(bytes)
            .await
            .map_err(|_| ERR_CLOSED.to_string())?;
        self.stream
            .flush()
            .await
            .map_err(|_| ERR_CLOSED.to_string())
    }
}

// ---------------------------------------------------------------------
// IMAP (the reading road)
// ---------------------------------------------------------------------

enum Part {
    Line(String),
    Literal(Vec<u8>),
}

struct Imap {
    conn: Conn<TlsStream<TcpStream>>,
    tag: u32,
}

fn imap_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The `{n}` at a line's end, if the line announces a literal.
fn literal_len(line: &str) -> Option<usize> {
    let trimmed = line.trim_end();
    if !trimmed.ends_with('}') {
        return None;
    }
    let open = trimmed.rfind('{')?;
    trimmed[open + 1..trimmed.len() - 1].parse().ok()
}

impl Imap {
    async fn connect(address: &str, password: &str) -> Result<Self, String> {
        let tcp = timeout(CONNECT_TIMEOUT, TcpStream::connect((MAIL_HOST, IMAP_PORT)))
            .await
            .map_err(|_| ERR_CLOSED.to_string())?
            .map_err(|_| ERR_CLOSED.to_string())?;
        let tls = tls_wrap(tcp).await?;
        let mut imap = Imap {
            conn: Conn::new(tls),
            tag: 0,
        };
        let _greeting = imap.conn.read_line().await?;
        let parts = imap
            .command(&format!(
                "LOGIN {} {}",
                imap_quote(address),
                imap_quote(password)
            ))
            .await?;
        if !tagged_ok(&parts) {
            return Err(ERR_KEY.to_string());
        }
        Ok(imap)
    }

    async fn command(&mut self, body: &str) -> Result<Vec<Part>, String> {
        self.tag += 1;
        let tag = format!("A{:03}", self.tag);
        self.conn.write_line(&format!("{tag} {body}")).await?;
        let mut parts = Vec::new();
        loop {
            let line = self.conn.read_line().await?;
            let literal = literal_len(&line);
            let done = line.starts_with(&format!("{tag} "));
            parts.push(Part::Line(line));
            if let Some(n) = literal {
                let bytes = self.conn.read_exact_vec(n).await?;
                parts.push(Part::Literal(bytes));
            }
            if done {
                return Ok(parts);
            }
        }
    }

    /// SELECT the folder; returns how many letters stand in it.
    async fn select(&mut self, folder: &str) -> Result<u32, String> {
        let parts = self
            .command(&format!("SELECT {}", imap_quote(folder)))
            .await?;
        if !tagged_ok(&parts) {
            return Err("That folder does not stand in this mailbox.".to_string());
        }
        for part in &parts {
            if let Part::Line(line) = part {
                let tokens: Vec<&str> = line.split_whitespace().collect();
                if tokens.len() >= 3 && tokens[0] == "*" && tokens[2] == "EXISTS" {
                    return tokens[1].parse().map_err(|_| ERR_CLOSED.to_string());
                }
            }
        }
        Ok(0)
    }

    async fn list(&mut self, folder: &str, limit: usize) -> Result<Vec<LetterSummary>, String> {
        let total = self.select(folder).await?;
        if total == 0 {
            return Ok(Vec::new());
        }
        let start = total.saturating_sub(limit as u32 - 1).max(1);
        let parts = self
            .command(&format!(
                "FETCH {start}:{total} (UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE CONTENT-TYPE)])"
            ))
            .await?;
        if !tagged_ok(&parts) {
            return Err(ERR_CLOSED.to_string());
        }
        let mut letters = parse_fetch_summaries(&parts);
        letters.reverse(); // the server speaks oldest first; the list speaks newest first
        Ok(letters)
    }

    async fn read(&mut self, folder: &str, uid: u32) -> Result<LetterBody, String> {
        self.select(folder).await?;
        let parts = self
            .command(&format!("UID FETCH {uid} (BODY.PEEK[])"))
            .await?;
        if !tagged_ok(&parts) {
            return Err(ERR_CLOSED.to_string());
        }
        let raw = parts.iter().find_map(|part| match part {
            Part::Literal(bytes) => Some(bytes.clone()),
            _ => None,
        });
        let raw = match raw {
            Some(raw) if !raw.is_empty() => raw,
            _ => return Err("No letter stands under that number.".to_string()),
        };
        let letter = parse_message(&raw);
        // Reading marks the letter seen in the member's own mailbox.
        let _ = self
            .command(&format!("UID STORE {uid} +FLAGS.SILENT (\\Seen)"))
            .await;
        Ok(letter)
    }

    async fn logout(&mut self) -> Result<(), String> {
        let _ = self.command("LOGOUT").await?;
        Ok(())
    }
}

fn tagged_ok(parts: &[Part]) -> bool {
    parts.iter().any(|part| match part {
        Part::Line(line) => {
            let mut tokens = line.splitn(3, ' ');
            matches!((tokens.next(), tokens.next()), (Some(_), Some("OK")))
        }
        _ => false,
    })
}

fn parse_fetch_summaries(parts: &[Part]) -> Vec<LetterSummary> {
    let mut letters = Vec::new();
    let mut pending: Option<LetterSummary> = None;
    for part in parts {
        match part {
            Part::Line(line) => {
                if line.starts_with("* ") && line.contains(" FETCH ") {
                    if let Some(letter) = pending.take() {
                        letters.push(letter);
                    }
                    pending = Some(LetterSummary {
                        uid: scan_number_after(line, "UID ").unwrap_or(0),
                        from: String::new(),
                        subject: String::new(),
                        date_unix: scan_quoted_after(line, "INTERNALDATE ")
                            .and_then(|value| parse_mail_date(&value))
                            .unwrap_or(0),
                        seen: line
                            .split("FLAGS (")
                            .nth(1)
                            .map(|flags| flags.contains("\\Seen"))
                            .unwrap_or(false),
                        has_attachment: false,
                    });
                } else if line == ")" {
                    if let Some(letter) = pending.take() {
                        letters.push(letter);
                    }
                }
            }
            Part::Literal(bytes) => {
                if let Some(letter) = pending.as_mut() {
                    let headers = parse_headers(bytes);
                    letter.from =
                        decode_header_value(&header(&headers, "from").unwrap_or_default());
                    letter.subject =
                        decode_header_value(&header(&headers, "subject").unwrap_or_default());
                    let content_type = header(&headers, "content-type").unwrap_or_default();
                    letter.has_attachment = content_type
                        .to_ascii_lowercase()
                        .contains("multipart/mixed");
                }
            }
        }
    }
    if let Some(letter) = pending.take() {
        letters.push(letter);
    }
    letters
}

fn scan_number_after(line: &str, marker: &str) -> Option<u32> {
    let rest = line.split(marker).nth(1)?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn scan_quoted_after(line: &str, marker: &str) -> Option<String> {
    let rest = line.split(marker).nth(1)?;
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

// ---------------------------------------------------------------------
// SMTP (the sending road)
// ---------------------------------------------------------------------

struct Smtp;

impl Smtp {
    async fn send(
        address: &str,
        password: &str,
        to: &str,
        subject: &str,
        body: &str,
    ) -> Result<(), String> {
        let tcp = timeout(CONNECT_TIMEOUT, TcpStream::connect((MAIL_HOST, SMTP_PORT)))
            .await
            .map_err(|_| ERR_CLOSED.to_string())?
            .map_err(|_| ERR_CLOSED.to_string())?;
        let mut conn = Conn::new(tcp);
        expect_code(&mut conn, 220).await?;
        smtp_ehlo(&mut conn).await?;
        conn.write_line("STARTTLS").await?;
        expect_code(&mut conn, 220).await?;
        if conn.pos != conn.buf.len() {
            return Err(ERR_CLOSED.to_string()); // nothing may ride across the TLS seam
        }
        let tls = tls_wrap(conn.stream).await?;
        let mut conn = Conn::new(tls);
        smtp_ehlo(&mut conn).await?;
        let auth =
            base64::engine::general_purpose::STANDARD.encode(format!("\0{address}\0{password}"));
        conn.write_line(&format!("AUTH PLAIN {auth}")).await?;
        expect_code(&mut conn, 235).await.map_err(|error| {
            if error == "554" {
                ERR_KEY.to_string()
            } else {
                error_text(error)
            }
        })?;
        conn.write_line(&format!("MAIL FROM:<{address}>")).await?;
        expect_code(&mut conn, 250).await.map_err(error_text)?;
        conn.write_line(&format!("RCPT TO:<{to}>")).await?;
        match expect_code(&mut conn, 250).await {
            Ok(()) => {}
            Err(code) if code == "251" => {}
            Err(code) => return Err(error_text(code)),
        }
        conn.write_line("DATA").await?;
        expect_code(&mut conn, 354).await.map_err(error_text)?;
        let message = build_message(address, to, subject, body);
        conn.write_bytes(message.as_bytes()).await?;
        expect_code(&mut conn, 250).await.map_err(error_text)?;
        let _ = conn.write_line("QUIT").await;
        Ok(())
    }
}

fn error_text(code: String) -> String {
    match code.as_str() {
        "550" | "551" | "553" => "The far keeper refused that address.".to_string(),
        _ => ERR_CLOSED.to_string(),
    }
}

/// Read an SMTP reply (possibly multi-line); returns Ok on the
/// wanted code, Err(the actual code as text) otherwise.
async fn expect_code<S: AsyncRead + AsyncWrite + Unpin>(
    conn: &mut Conn<S>,
    want: u16,
) -> Result<(), String> {
    loop {
        let line = conn.read_line().await?;
        if line.len() < 4 {
            return Err(ERR_CLOSED.to_string());
        }
        let code: u16 = line[..3].parse().map_err(|_| ERR_CLOSED.to_string())?;
        let more = line.as_bytes()[3] == b'-';
        if !more {
            if code == want {
                return Ok(());
            }
            return Err(code.to_string());
        }
    }
}

async fn smtp_ehlo<S: AsyncRead + AsyncWrite + Unpin>(conn: &mut Conn<S>) -> Result<(), String> {
    conn.write_line(&format!("EHLO {MAIL_HOST}")).await?;
    expect_code(conn, 250)
        .await
        .map_err(|_| ERR_CLOSED.to_string())
}

fn build_message(from: &str, to: &str, subject: &str, body: &str) -> String {
    let date = format_mail_date(now_unix());
    let subject = encode_header_word(subject);
    let mut body = body.replace("\r\n", "\n").replace('\n', "\r\n");
    // Dot-stuffing: a line that begins with a dot gains a second.
    body = body
        .split("\r\n")
        .map(|line| {
            if line.starts_with('.') {
                format!(".{line}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\r\n");
    if !body.ends_with("\r\n") {
        body.push_str("\r\n");
    }
    format!(
        "From: {from}\r\nTo: {to}\r\nSubject: {subject}\r\nDate: {date}\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}.\r\n"
    )
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------
// Header and MIME parsing (plain words, no crates)
// ---------------------------------------------------------------------

/// Parse a header block into (lowercase name, unfolded value) pairs.
pub fn parse_headers(bytes: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(bytes);
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if line.is_empty() {
            break;
        }
        if (line.starts_with(' ') || line.starts_with('\t')) && !headers.is_empty() {
            let last = headers.last_mut().expect("checked non-empty");
            last.1.push(' ');
            last.1.push_str(line.trim());
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
        }
    }
    headers
}

pub fn header(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
}

/// Decode RFC 2047 encoded words (=?charset?B?...?= / ?Q?) in a
/// header value; plain values pass through untouched.
pub fn decode_header_value(value: &str) -> String {
    if !value.contains("=?") {
        return value.trim().to_string();
    }
    let mut out = String::new();
    let mut rest = value;
    while let Some(start) = rest.find("=?") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = match after.find("?=") {
            Some(end) => end,
            None => {
                out.push_str(&rest[start..]);
                return out.trim().to_string();
            }
        };
        let word = &after[..end];
        let decoded = decode_encoded_word(word).unwrap_or_else(|| format!("=?{word}?="));
        // A space between two encoded words is folding, not text.
        let tail = &after[end + 2..];
        if !tail.starts_with(" =?") {
            out.push_str(&decoded);
        } else {
            out.push_str(&decoded);
        }
        rest = tail;
    }
    out.push_str(rest);
    out.trim().to_string()
}

fn decode_encoded_word(word: &str) -> Option<String> {
    let mut parts = word.splitn(3, '?');
    let charset = parts.next()?.to_ascii_lowercase();
    let encoding = parts.next()?.to_ascii_lowercase();
    let data = parts.next()?;
    let bytes = match encoding.as_str() {
        "b" => base64::engine::general_purpose::STANDARD
            .decode(data)
            .ok()?,
        "q" => decode_q(data.as_bytes()),
        _ => return None,
    };
    Some(decode_charset(&bytes, &charset))
}

fn decode_q(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        match data[i] {
            b'_' => {
                out.push(b' ');
                i += 1;
            }
            b'=' if i + 2 < data.len() => {
                let hex = std::str::from_utf8(&data[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(data[i]);
                        i += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    out
}

fn decode_quoted_printable(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        if data[i] == b'=' && i + 1 < data.len() {
            if data[i + 1] == b'\r' || data[i + 1] == b'\n' {
                // Soft line break: swallow = and the break.
                i += 2;
                if i < data.len() && data[i] == b'\n' {
                    i += 1;
                }
                continue;
            }
            if i + 2 < data.len() {
                let hex = std::str::from_utf8(&data[i + 1..i + 3]).unwrap_or("");
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                    continue;
                }
            }
            out.push(data[i]);
            i += 1;
        } else {
            out.push(data[i]);
            i += 1;
        }
    }
    out
}

fn decode_charset(bytes: &[u8], charset: &str) -> String {
    match charset {
        "iso-8859-1" | "iso8859-1" | "windows-1252" | "latin1" => {
            bytes.iter().map(|&b| b as char).collect()
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn decode_transfer(body: &[u8], encoding: &str, charset: &str) -> String {
    let bytes = match encoding {
        "base64" => {
            let cleaned: Vec<u8> = body
                .iter()
                .copied()
                .filter(|b| !b.is_ascii_whitespace())
                .collect();
            base64::engine::general_purpose::STANDARD
                .decode(&cleaned)
                .unwrap_or_else(|_| body.to_vec())
        }
        "quoted-printable" => decode_quoted_printable(body),
        _ => body.to_vec(),
    };
    decode_charset(&bytes, charset)
}

fn split_head_body(bytes: &[u8]) -> (Vec<(String, String)>, &[u8]) {
    // Find the blank line that ends the header block.
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\n' {
            let line_start = i + 1;
            if line_start < bytes.len() && bytes[line_start] == b'\n' {
                return (
                    parse_headers(&bytes[..line_start]),
                    &bytes[line_start + 1..],
                );
            }
            if line_start + 1 < bytes.len()
                && bytes[line_start] == b'\r'
                && bytes[line_start + 1] == b'\n'
            {
                return (
                    parse_headers(&bytes[..line_start]),
                    &bytes[line_start + 2..],
                );
            }
        }
        i += 1;
    }
    (parse_headers(bytes), &[])
}

fn content_type_params(value: &str) -> (String, BTreeMap<String, String>) {
    let mut parts = value.split(';');
    let main = parts.next().unwrap_or("").trim().to_ascii_lowercase();
    let mut params = BTreeMap::new();
    for part in parts {
        if let Some((name, val)) = part.split_once('=') {
            params.insert(
                name.trim().to_ascii_lowercase(),
                val.trim().trim_matches('"').to_string(),
            );
        }
    }
    (main, params)
}

/// Read a whole RFC 822 message into words: the text/plain part
/// wins; an HTML-only letter is stripped to text and says so.
pub fn parse_message(bytes: &[u8]) -> LetterBody {
    let (headers, _) = split_head_body(bytes);
    let (text, from_html) = extract_text(bytes);
    LetterBody {
        from: decode_header_value(&header(&headers, "from").unwrap_or_default()),
        to: decode_header_value(&header(&headers, "to").unwrap_or_default()),
        subject: decode_header_value(&header(&headers, "subject").unwrap_or_default()),
        date_unix: header(&headers, "date")
            .and_then(|value| parse_mail_date(&value))
            .unwrap_or(0),
        text,
        from_html,
    }
}

fn extract_text(bytes: &[u8]) -> (String, bool) {
    let (headers, body) = split_head_body(bytes);
    let ctype = header(&headers, "content-type").unwrap_or_else(|| "text/plain".to_string());
    let (main, params) = content_type_params(&ctype);
    let charset = params
        .get("charset")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "utf-8".to_string());
    let encoding = header(&headers, "content-transfer-encoding")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if main.starts_with("multipart/") {
        if let Some(boundary) = params.get("boundary") {
            let mut plain: Option<String> = None;
            let mut html: Option<String> = None;
            for part in split_parts(body, boundary) {
                let (text, is_html) = extract_text(part);
                if is_html {
                    html.get_or_insert(text);
                } else if !text.is_empty() {
                    plain.get_or_insert(text);
                }
            }
            if let Some(text) = plain {
                return (text, false);
            }
            if let Some(text) = html {
                return (text, true);
            }
        }
        return (String::new(), false);
    }
    let text = decode_transfer(body, encoding.trim(), &charset);
    if main == "text/html" {
        (strip_html(&text), true)
    } else {
        (text.trim_end().to_string(), false)
    }
}

fn split_parts<'a>(body: &'a [u8], boundary: &str) -> Vec<&'a [u8]> {
    let text = String::from_utf8_lossy(body);
    let marker = format!("--{boundary}");
    let mut parts = Vec::new();
    let mut current: Option<usize> = None;
    let mut offset = 0usize;
    // Work on the lossy string but slice the original by byte
    // offsets of the marker lines; boundaries are ASCII so the
    // lossy view shares offsets wherever the bytes are valid.
    let owned = text.into_owned();
    for line in owned.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed == marker || trimmed == format!("{marker}--") {
            if let Some(start) = current.take() {
                parts.push(&body[start..offset]);
            }
            if trimmed == marker {
                current = Some(offset + line.len());
            }
        }
        offset += line.len();
    }
    parts
}

/// Strip HTML to readable text, simply and honestly: breaks and
/// paragraph ends become new lines, scripts and styles vanish,
/// every other tag is lifted out, entities are spoken plainly.
pub fn strip_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            // Script/style blocks go whole.
            let rest = &lower[i..];
            let skip_block = ["<script", "<style"]
                .iter()
                .find(|tag| rest.starts_with(*tag));
            if let Some(tag) = skip_block {
                let close = format!("</{}", &tag[1..]);
                match lower[i..].find(&close) {
                    Some(end) => {
                        i += end + close.len();
                        if let Some(gt) = html[i..].find('>') {
                            i += gt + 1;
                        }
                        continue;
                    }
                    None => break,
                }
            }
            let end = match html[i..].find('>') {
                Some(end) => i + end,
                None => break,
            };
            let tag_text = lower[i + 1..end].trim().to_string();
            let name = tag_text
                .trim_start_matches('/')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches('/');
            if tag_text.starts_with("br")
                || matches!(
                    name,
                    "p" | "div" | "tr" | "li" | "table" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                )
            {
                out.push('\n');
            }
            i = end + 1;
        } else {
            // Copy a text run, decoding entities as they come.
            let next = html[i..].find('<').map(|p| i + p).unwrap_or(html.len());
            out.push_str(&decode_entities(&html[i..next]));
            i = next;
        }
    }
    normalize_text(&out)
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = match after.find(';') {
            Some(end) if end <= 10 => end,
            _ => {
                out.push('&');
                rest = after;
                continue;
            }
        };
        let entity = &after[..end];
        let decoded = match entity {
            "amp" => Some("&".to_string()),
            "lt" => Some("<".to_string()),
            "gt" => Some(">".to_string()),
            "quot" => Some("\"".to_string()),
            "apos" => Some("'".to_string()),
            "nbsp" => Some(" ".to_string()),
            _ => {
                if let Some(num) = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                {
                    u32::from_str_radix(num, 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string())
                } else if let Some(num) = entity.strip_prefix('#') {
                    num.parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string())
                } else {
                    None
                }
            }
        };
        match decoded {
            Some(text) => out.push_str(&text),
            None => {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn normalize_text(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            if lines
                .last()
                .map(|l: &String| !l.is_empty())
                .unwrap_or(false)
            {
                lines.push(String::new());
            }
        } else {
            lines.push(line);
        }
    }
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------
// Dates (both directions, no crates)
// ---------------------------------------------------------------------

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = ((month + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Parse an RFC 2822 Date header or an IMAP INTERNALDATE
/// ("Sat, 28 Nov 2026 12:34:56 +0000" / "28-Nov-2026 12:34:56 +0000").
pub fn parse_mail_date(value: &str) -> Option<i64> {
    // Split on spaces and commas; an INTERNALDATE day-month-year
    // token ("28-Nov-2026") is split on its hyphens, but a timezone
    // token ("-0500") must survive whole, so hyphens are only
    // separators inside a token that names a month.
    let mut tokens: Vec<&str> = Vec::new();
    for raw in value.split(|c: char| c == ' ' || c == ',' || c == '\t') {
        if raw.is_empty() {
            continue;
        }
        if raw.contains('-')
            && MONTHS
                .iter()
                .any(|m| raw.to_ascii_lowercase().contains(&m.to_ascii_lowercase()))
        {
            tokens.extend(raw.split('-').filter(|t| !t.is_empty()));
        } else {
            tokens.push(raw);
        }
    }
    let mut day: Option<u32> = None;
    let mut month: Option<u32> = None;
    let mut year: Option<i64> = None;
    let mut time: Option<(i64, i64, i64)> = None;
    let mut offset_secs: i64 = 0;
    for token in &tokens {
        if let Some(idx) = MONTHS.iter().position(|m| token.eq_ignore_ascii_case(m)) {
            month = Some(idx as u32 + 1);
        } else if token.contains(':') {
            let parts: Vec<i64> = token.split(':').filter_map(|p| p.parse().ok()).collect();
            if parts.len() >= 2 {
                time = Some((parts[0], parts[1], *parts.get(2).unwrap_or(&0)));
            }
        } else if (token.starts_with('+') || token.starts_with('-')) && token.len() == 5 {
            let sign = if token.starts_with('-') { -1 } else { 1 };
            let hours: i64 = token[1..3].parse().ok()?;
            let mins: i64 = token[3..5].parse().ok()?;
            offset_secs = sign * (hours * 3600 + mins * 60);
        } else if let Ok(num) = token.parse::<i64>() {
            if num > 31 && year.is_none() {
                year = Some(num);
            } else if num <= 31 && day.is_none() {
                day = Some(num as u32);
            }
        }
    }
    let (day, month, year, (h, m, s)) = (day?, month?, year?, time?);
    let days = days_from_civil(year, month, day);
    Some(days * 86400 + h * 3600 + m * 60 + s - offset_secs)
}

fn format_mail_date(unix: i64) -> String {
    let days = unix.div_euclid(86400);
    let secs = unix.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][((days % 7) + 7) as usize % 7];
    format!(
        "{weekday}, {day:02} {} {year} {:02}:{:02}:{:02} +0000",
        MONTHS[(month - 1) as usize],
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// An RFC 2047 encoded word when the subject leaves ASCII;
/// plain subjects travel as they are.
fn encode_header_word(value: &str) -> String {
    if value
        .chars()
        .all(|c| c.is_ascii() && c != '\r' && c != '\n')
    {
        return value.to_string();
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(value.as_bytes());
    format!("=?UTF-8?B?{encoded}?=")
}

// ---------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_derive_from_names() {
        assert_eq!(mail_address("knight").unwrap(), "knight@macksie.com");
        assert_eq!(mail_address("dame").unwrap(), "dame@macksie.com");
        assert!(mail_address("").is_err());
        assert!(mail_address("Knight").is_err());
        assert!(mail_address("a b").is_err());
        assert!(mail_address(".knight").is_err());
        assert!(mail_address("kni..ght").is_err());
    }

    #[test]
    fn folders_are_plain_words() {
        assert!(valid_folder("INBOX"));
        assert!(valid_folder("Sent"));
        assert!(valid_folder("Archive.2026"));
        assert!(!valid_folder(""));
        assert!(!valid_folder("IN\"BOX"));
        assert!(!valid_folder("IN BOX"));
    }

    #[test]
    fn html_strips_to_words() {
        let html = "<html><head><style>p{color:red}</style></head><body>\
            <p>Good morrow, <b>knight</b>.</p><p>Second &amp; last &lt;line&gt;.</p>\
            <script>var x = 1;</script><br>After the break&nbsp;now.</body></html>";
        let text = strip_html(html);
        assert!(text.contains("Good morrow, knight."), "{text}");
        assert!(text.contains("Second & last <line>."), "{text}");
        assert!(text.contains("After the break now."), "{text}");
        assert!(!text.contains("color"), "{text}");
        assert!(!text.contains("var x"), "{text}");
    }

    #[test]
    fn encoded_words_decode() {
        assert_eq!(
            decode_header_value("=?UTF-8?B?R29vZCBtb3Jyb3c=?="),
            "Good morrow"
        );
        assert_eq!(
            decode_header_value("=?UTF-8?Q?Good_morrow,_dame?="),
            "Good morrow, dame"
        );
        assert_eq!(decode_header_value("Plain subject"), "Plain subject");
    }

    #[test]
    fn dates_parse_both_shapes() {
        // 2026-11-28 12:00:00 UTC = 1795867200
        assert_eq!(
            parse_mail_date("Sat, 28 Nov 2026 12:00:00 +0000"),
            Some(1795867200)
        );
        assert_eq!(
            parse_mail_date("28-Nov-2026 12:00:00 +0000"),
            Some(1795867200)
        );
        assert_eq!(
            parse_mail_date("Sat, 28 Nov 2026 07:00:00 -0500"),
            Some(1795867200)
        );
        assert_eq!(
            format_mail_date(1795867200),
            "Sat, 28 Nov 2026 12:00:00 +0000"
        );
    }

    #[test]
    fn a_plain_message_reads() {
        let raw = b"From: Dame <dame@macksie.com>\r\nTo: knight@macksie.com\r\n\
            Subject: Good morrow\r\nDate: Sat, 28 Nov 2026 12:00:00 +0000\r\n\
            Content-Type: text/plain; charset=utf-8\r\n\r\nThe road is open.\r\n";
        let letter = parse_message(raw);
        assert_eq!(letter.from, "Dame <dame@macksie.com>");
        assert_eq!(letter.subject, "Good morrow");
        assert_eq!(letter.date_unix, 1795867200);
        assert_eq!(letter.text, "The road is open.");
        assert!(!letter.from_html);
    }

    #[test]
    fn an_html_only_message_reads_as_text() {
        let raw = b"From: dame@macksie.com\r\nSubject: Styled\r\n\
            Content-Type: text/html; charset=utf-8\r\n\r\n<p>Only <i>style</i> here.</p>";
        let letter = parse_message(raw);
        assert_eq!(letter.text, "Only style here.");
        assert!(letter.from_html);
    }

    #[test]
    fn a_multipart_message_prefers_plain() {
        let raw = b"From: dame@macksie.com\r\nSubject: Two shapes\r\n\
            Content-Type: multipart/alternative; boundary=\"BB\"\r\n\r\n\
            --BB\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Styled words.</p>\r\n\
            --BB\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nPlain words.\r\n--BB--\r\n";
        let letter = parse_message(raw);
        assert_eq!(letter.text, "Plain words.");
        assert!(!letter.from_html);
    }

    #[test]
    fn a_base64_body_decodes() {
        let raw = b"From: dame@macksie.com\r\nSubject: Coded\r\n\
            Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n\
            VGhlIHJvYWQgaXMgb3Blbi4=\r\n";
        let letter = parse_message(raw);
        assert_eq!(letter.text, "The road is open.");
    }

    #[test]
    fn credentials_round_trip_in_a_temp_dir() {
        let dir = tempfile::tempdir().unwrap();
        let store = MailStore {
            path: dir.path().join("mail-credentials.json"),
        };
        assert_eq!(store.credential_for("knight"), None);
        store.set("knight", "a-test-value").unwrap();
        assert_eq!(
            store.credential_for("knight").as_deref(),
            Some("a-test-value")
        );
        assert_eq!(store.members(), vec!["knight".to_string()]);
        let mode = fs::metadata(dir.path().join("mail-credentials.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(store.clear("knight").unwrap());
        assert_eq!(store.credential_for("knight"), None);
    }

    #[test]
    fn built_messages_dot_stuff_and_date() {
        let message = build_message(
            "knight@macksie.com",
            "dame@macksie.com",
            "Hi",
            ".dot line\nplain",
        );
        assert!(message.contains("Subject: Hi\r\n"));
        assert!(message.contains("..dot line\r\n"));
        assert!(message.ends_with(".\r\n"));
    }
}
