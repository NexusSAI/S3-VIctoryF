#![cfg(windows)]

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_APP_ID: &str = "0";

#[derive(Clone, Debug)]
pub struct Presence {
    pub state: String,
    pub details: String,
    pub large_image: String,
    pub large_text: String,
    pub start_timestamp: Option<i64>,
}

impl Default for Presence {
    fn default() -> Self {
        Self {
            state: String::new(),
            details: String::new(),
            large_image: "logo".to_owned(),
            large_text: "VIctory".to_owned(),
            start_timestamp: Some(now_unix()),
        }
    }
}

enum Msg {
    Set(Presence),
    Clear,
    Shutdown,
}

pub struct Discord {
    tx: Option<mpsc::Sender<Msg>>,
}

impl Discord {
    pub fn start(initial: Presence) -> Self {
        let app_id = std::env::var("VICTORY_DISCORD_APP_ID")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_APP_ID.to_owned());
        if app_id == "0" || app_id.trim().is_empty() {
            eprintln!("discord rich presence disabled (set VICTORY_DISCORD_APP_ID)");
            return Self { tx: None };
        }

        let (tx, rx) = mpsc::channel::<Msg>();
        std::thread::Builder::new()
            .name("discord-rpc".into())
            .spawn(move || run(rx, app_id, initial))
            .ok();
        Self { tx: Some(tx) }
    }

    pub fn set(&self, presence: Presence) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Set(presence));
        }
    }

    pub fn clear(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Clear);
        }
    }
}

impl Drop for Discord {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Msg::Shutdown);
        }
    }
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn run(rx: mpsc::Receiver<Msg>, app_id: String, initial: Presence) {
    let mut client = Client::new(app_id);
    if let Err(e) = client.connect_and_set(initial.clone()) {
        eprintln!("discord rich presence: connect failed: {e}");
    }

    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Set(p) => {
                if let Err(e) = client.set_activity(p) {
                    eprintln!("discord rich presence: set failed: {e}");
                }
            }
            Msg::Clear => {
                let _ = client.clear_activity();
            }
            Msg::Shutdown => {
                let _ = client.clear_activity();
                client.close();
                break;
            }
        }
    }
}

struct Client {
    app_id: String,
    pipe: Option<std::fs::File>,
    pid: u32,
}

impl Client {
    fn new(app_id: String) -> Self {
        Self {
            app_id,
            pipe: None,
            pid: std::process::id(),
        }
    }

    fn connect_and_set(&mut self, presence: Presence) -> std::io::Result<()> {
        self.connect()?;
        self.set_activity(presence)
    }

    fn connect(&mut self) -> std::io::Result<()> {
        self.close();
        for i in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{i}");
            let file = OpenOptions::new().read(true).write(true).open(&path);
            match file {
                Ok(f) => {
                    self.pipe = Some(f);
                    let hs = format!(r#"{{"v":1,"client_id":"{}"}}"#, json_escape(&self.app_id));
                    self.send_frame(0, &hs)?;
                    let _ = self.read_frame(); // handshake response
                    eprintln!("discord rich presence connected: {path}");
                    return Ok(());
                }
                Err(_) => continue,
            }
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no discord ipc pipe",
        ))
    }

    fn ensure(&mut self) -> std::io::Result<()> {
        if self.pipe.is_some() {
            return Ok(());
        }
        self.connect()
    }

    fn set_activity(&mut self, p: Presence) -> std::io::Result<()> {
        self.ensure()?;
        let payload = activity_payload(&self.app_id, self.pid, &p, false);
        self.send_frame(1, &payload)?;
        match self.read_frame() {
            Ok((op, body)) => {
                if op == 1 && body.contains("\"evt\":\"ERROR\"") {
                    eprintln!("discord rich presence: {body}");
                }
            }
            Err(e) => {
                self.close();
                return Err(e);
            }
        }
        Ok(())
    }

    fn clear_activity(&mut self) -> std::io::Result<()> {
        if self.ensure().is_err() {
            return Ok(());
        }
        let payload = activity_payload(&self.app_id, self.pid, &Presence::default(), true);
        match self.send_frame(1, &payload) {
            Ok(()) => {
                let _ = self.read_frame();
                Ok(())
            }
            Err(_) => {
                self.close();
                Ok(())
            }
        }
    }

    fn send_frame(&mut self, opcode: u32, json: &str) -> std::io::Result<()> {
        let Some(pipe) = self.pipe.as_mut() else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotConnected, "no pipe"));
        };
        let bytes = json.as_bytes();
        let mut header = [0u8; 8];
        header[..4].copy_from_slice(&opcode.to_le_bytes());
        header[4..].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        pipe.write_all(&header)?;
        pipe.write_all(bytes)?;
        pipe.flush()?;
        Ok(())
    }

    fn read_frame(&mut self) -> std::io::Result<(u32, String)> {
        let Some(pipe) = self.pipe.as_mut() else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotConnected, "no pipe"));
        };
        let mut header = [0u8; 8];
        pipe.read_exact(&mut header)?;
        let opcode = u32::from_le_bytes(header[..4].try_into().unwrap());
        let len = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
        let mut buf = vec![0u8; len];
        pipe.read_exact(&mut buf)?;
        Ok((opcode, String::from_utf8_lossy(&buf).into_owned()))
    }

    fn close(&mut self) {
        self.pipe.take();
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn activity_payload(_app_id: &str, pid: u32, p: &Presence, clear: bool) -> String {
    let nonce = format!("{}-{}", pid, now_unix());
    if clear {
        return format!(
            r#"{{"nonce":"{}","cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":null}}}}"#,
            json_escape(&nonce),
            pid
        );
    }

    let mut activity = String::from("{");
    let mut first = true;
    let push = |k: &str, v: String, activity: &mut String, first: &mut bool| {
        if !*first {
            activity.push(',');
        }
        *first = false;
        activity.push_str(&format!(r#""{}":{}"#, k, v));
    };

    if !p.details.is_empty() {
        push("details", format!(r#""{}""#, json_escape(&p.details)), &mut activity, &mut first);
    }
    if !p.state.is_empty() {
        push("state", format!(r#""{}""#, json_escape(&p.state)), &mut activity, &mut first);
    }
    if let Some(ts) = p.start_timestamp {
        push("timestamps", format!(r#"{{"start":{}}}"#, ts), &mut activity, &mut first);
    }
    if !p.large_image.is_empty() || !p.large_text.is_empty() {
        let mut assets = String::from("{");
        let mut af = true;
        if !p.large_image.is_empty() {
            assets.push_str(&format!(r#""large_image":"{}""#, json_escape(&p.large_image)));
            af = false;
        }
        if !p.large_text.is_empty() {
            if !af { assets.push(','); }
            assets.push_str(&format!(r#""large_text":"{}""#, json_escape(&p.large_text)));
        }
        assets.push('}');
        push("assets", assets, &mut activity, &mut first);
    }
    // instance must be true/false; Discord expects boolean
    push("instance", "false".to_owned(), &mut activity, &mut first);
    activity.push('}');

    format!(
        r#"{{"nonce":"{}","cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":{}}}}}"#,
        json_escape(&nonce),
        pid,
        activity
    )
}
