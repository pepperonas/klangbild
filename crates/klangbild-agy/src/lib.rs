use chrono::{DateTime, Local, Timelike};
use klangbild_core::errors::{describe_io_error, detail_line, shorten, with_detail};
use klangbild_core::{AgyProgressEvent, NeonModel, QuotaLine};
use regex::Regex;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Mutex;

#[derive(Debug, Error)]
pub enum AgyError {
    #[error("{}", spawn_message(.path, .source))]
    Spawn {
        path: String,
        source: std::io::Error,
    },
    #[error("{0}")]
    Failed(AgyFailure),
    #[error("Die Erstellung wurde abgebrochen.")]
    Cancelled,
}

fn spawn_message(path: &str, source: &std::io::Error) -> String {
    if source.kind() == std::io::ErrorKind::NotFound {
        format!(
            "Antigravity (agy) ist nicht installiert oder wurde nicht gefunden (gesucht: {path}). \
             Bitte die Antigravity-CLI installieren und mit `agy login` anmelden."
        )
    } else {
        format!(
            "Antigravity (agy) konnte nicht gestartet werden – {}.",
            describe_io_error(source)
        )
    }
}

/// Why an Antigravity turn failed, sorted into cases the user can act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgyFailure {
    /// The subscription quota is used up (`RESOURCE_EXHAUSTED`, HTTP 429).
    QuotaExhausted {
        /// Human-readable wait, e.g. "13 Std. 22 Min.".
        resets_in: Option<String>,
        /// Local clock time of the reset, e.g. "13:21 Uhr" or "20.12. um 13:21 Uhr".
        resets_at: Option<String>,
    },
    /// Not signed in or the login expired.
    NotSignedIn,
    /// Signed in, but the account may not use this model or feature.
    NoAccess,
    /// The Antigravity service is overloaded or down.
    ServiceUnavailable,
    /// No connection to the Antigravity service.
    Network,
    /// Anything else; `detail` is a short technical line.
    Other { detail: Option<String> },
}

impl std::fmt::Display for AgyFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let msg = match self {
            AgyFailure::QuotaExhausted {
                resets_in,
                resets_at,
            } => {
                let when = match (resets_in, resets_at) {
                    (Some(i), Some(a)) => format!(" Es wird in {i} zurückgesetzt (ca. {a})."),
                    (Some(i), None) => format!(" Es wird in {i} zurückgesetzt."),
                    (None, Some(a)) => format!(" Es wird ca. {a} zurückgesetzt."),
                    (None, None) => String::new(),
                };
                format!(
                    "Dein Antigravity-Kontingent ist aufgebraucht.{when} \
                     Bis dahin kannst du weiter Referenzen laden und analysieren, \
                     neue Werke erst danach – oder nach einem Upgrade deines Abos."
                )
            }
            AgyFailure::NotSignedIn => "Du bist bei Antigravity nicht (mehr) angemeldet. \
                 Bitte im Terminal `agy login` ausführen und es dann erneut versuchen."
                .to_string(),
            AgyFailure::NoAccess => "Dein Antigravity-Konto hat keinen Zugriff auf dieses Modell. \
                 Bitte ein anderes Modell wählen oder das Abo prüfen."
                .to_string(),
            AgyFailure::ServiceUnavailable => {
                "Antigravity ist gerade überlastet oder nicht erreichbar. \
                 Bitte in ein paar Minuten erneut versuchen."
                    .to_string()
            }
            AgyFailure::Network => "Keine Verbindung zu Antigravity. \
                 Bitte die Internetverbindung prüfen und erneut versuchen."
                .to_string(),
            AgyFailure::Other { detail } => with_detail(
                "Antigravity konnte das Werk nicht fertigstellen. Bitte erneut versuchen.",
                detail.as_deref(),
            ),
        };
        f.write_str(&msg)
    }
}

#[derive(Deserialize, Default)]
struct RawAgyError {
    short_error: Option<String>,
    status: Option<String>,
    error_code: Option<u16>,
}

/// Extracts the JSON object that `agy` prints after `AGY_ERROR:`.
fn parse_agy_error_json(text: &str) -> Option<RawAgyError> {
    let start = text.find("AGY_ERROR:")? + "AGY_ERROR:".len();
    let rest = text[start..].trim_start();
    let mut de = serde_json::Deserializer::from_str(rest).into_iter::<RawAgyError>();
    de.next()?.ok()
}

/// Parses "Resets in 13h21m55s" (also "45m", "2h", "30s").
fn parse_reset_seconds(text: &str) -> Option<i64> {
    let re = Regex::new(
        r"(?i)resets in\s+(?:(\d+)\s*d)?\s*(?:(\d+)\s*h)?\s*(?:(\d+)\s*m)?\s*(?:(\d+)\s*s)?",
    )
    .expect("valid reset regex");
    let cap = re.captures(text)?;
    let num = |i: usize| -> i64 {
        cap.get(i)
            .and_then(|m| m.as_str().parse::<i64>().ok())
            .unwrap_or(0)
    };
    let total = num(1) * 86_400 + num(2) * 3_600 + num(3) * 60 + num(4);
    (total > 0).then_some(total)
}

/// "13 Std. 22 Min." – minutes are rounded up so the stated time is never too early.
fn format_wait(seconds: i64) -> String {
    let minutes = (seconds + 59) / 60;
    let (d, h, m) = (minutes / 1440, (minutes % 1440) / 60, minutes % 60);
    let mut parts = Vec::new();
    if d > 0 {
        parts.push(if d == 1 {
            "1 Tag".to_string()
        } else {
            format!("{d} Tagen")
        });
    }
    if h > 0 {
        parts.push(format!("{h} Std."));
    }
    if m > 0 || parts.is_empty() {
        parts.push(format!("{m} Min."));
    }
    parts.join(" ")
}

fn format_reset_time(now: DateTime<Local>, seconds: i64) -> String {
    // Round up to the full minute, like `format_wait`, so the time is never too early.
    let exact = now + chrono::Duration::seconds(seconds);
    let at = if exact.second() > 0 || exact.nanosecond() > 0 {
        exact + chrono::Duration::seconds(60 - i64::from(exact.second()))
            - chrono::Duration::nanoseconds(i64::from(exact.nanosecond()))
    } else {
        exact
    };
    if at.date_naive() == now.date_naive() {
        format!("{} Uhr", at.format("%H:%M"))
    } else if at.date_naive() == now.date_naive().succ_opt().unwrap_or(at.date_naive()) {
        format!("morgen um {} Uhr", at.format("%H:%M"))
    } else {
        format!("am {} um {} Uhr", at.format("%d.%m."), at.format("%H:%M"))
    }
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

/// Sorts the raw output of a failed `agy` run into an [`AgyFailure`].
pub fn classify_agy_failure(raw: &str, now: DateTime<Local>) -> AgyFailure {
    let json = parse_agy_error_json(raw).unwrap_or_default();
    let status = json.status.unwrap_or_default().to_ascii_uppercase();
    let code = json.error_code.unwrap_or(0);
    let lower = raw.to_ascii_lowercase();

    if status == "RESOURCE_EXHAUSTED"
        || code == 429
        || contains_any(&lower, &["quota reached", "quota exceeded", "rate limit"])
    {
        let secs = parse_reset_seconds(raw);
        return AgyFailure::QuotaExhausted {
            resets_in: secs.map(format_wait),
            resets_at: secs.map(|s| format_reset_time(now, s)),
        };
    }
    if status == "UNAUTHENTICATED"
        || code == 401
        || contains_any(
            &lower,
            &[
                "not logged in",
                "not signed in",
                "please log in",
                "agy login",
                "login required",
            ],
        )
    {
        return AgyFailure::NotSignedIn;
    }
    if status == "PERMISSION_DENIED" || code == 403 {
        return AgyFailure::NoAccess;
    }
    if matches!(status.as_str(), "UNAVAILABLE" | "INTERNAL")
        || matches!(code, 500 | 502 | 503)
        || contains_any(&lower, &["overloaded", "service unavailable"])
    {
        return AgyFailure::ServiceUnavailable;
    }
    if status == "DEADLINE_EXCEEDED"
        || code == 504
        || contains_any(
            &lower,
            &[
                "connection refused",
                "no such host",
                "network is unreachable",
                "dial tcp",
                "i/o timeout",
                "tls handshake",
            ],
        )
    {
        return AgyFailure::Network;
    }

    let detail = json
        .short_error
        .map(|s| shorten(s.trim(), 220))
        .or_else(|| {
            let without_json = match raw.find("AGY_ERROR:") {
                Some(i) => &raw[..i],
                None => raw,
            };
            detail_line(without_json)
        });
    AgyFailure::Other { detail }
}

#[derive(Debug, Clone)]
pub struct AgyTurnRequest<'a> {
    pub job_id: &'a str,
    pub model: NeonModel,
    pub prompt: &'a str,
    pub workspace_dir: &'a Path,
    pub extra_dirs: &'a [PathBuf],
    pub resume_conversation_id: Option<&'a str>,
}

#[derive(Debug, Clone)]
pub struct AgyTurnOutcome {
    pub conversation_id: Option<String>,
    pub response_text: String,
    pub duration_seconds: f64,
}

#[derive(Debug, Clone)]
pub struct AgyRunner {
    pub agy_bin: PathBuf,
    active_pid: Arc<Mutex<Option<u32>>>,
}

fn enriched_macos_path() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let base =
        std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin:/usr/sbin:/sbin".to_string());
    format!("{home}/.local/bin:{home}/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:{base}")
}

impl AgyRunner {
    pub fn discover() -> Self {
        let mut candidates = Vec::new();
        if let Ok(home) = std::env::var("HOME") {
            candidates.push(Path::new(&home).join(".local/bin/agy"));
        }
        candidates.push(PathBuf::from("/opt/homebrew/bin/agy"));
        candidates.push(PathBuf::from("/usr/local/bin/agy"));
        let mut agy_bin = PathBuf::from("agy");
        for p in candidates {
            if p.exists() {
                agy_bin = p;
                break;
            }
        }
        Self {
            agy_bin,
            active_pid: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn cancel_active(&self) -> bool {
        let mut guard = self.active_pid.lock().await;
        if let Some(pid) = guard.take() {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status()
                .await;
            return true;
        }
        false
    }

    /// Queries `agy usage` to display remaining Antigravity Neon Subscription quota in the Studio status bar.
    pub async fn fetch_quota(&self) -> Vec<QuotaLine> {
        let out = match Command::new(&self.agy_bin)
            .env("PATH", enriched_macos_path())
            .arg("usage")
            .output()
            .await
        {
            Ok(o) => o,
            Err(_) => return Vec::new(),
        };
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        parse_agy_usage(&combined)
    }

    /// Executes an Antigravity Neon turn (`new` or `--resume <conversation_id>`), streaming NDJSON events in real time.
    pub async fn run_turn<F>(
        &self,
        req: AgyTurnRequest<'_>,
        mut on_event: F,
    ) -> Result<AgyTurnOutcome, AgyError>
    where
        F: FnMut(AgyProgressEvent) + Send,
    {
        on_event(AgyProgressEvent::Started {
            job_id: req.job_id.to_string(),
            model: req.model.cli_id().to_string(),
        });

        let mut cmd = Command::new(&self.agy_bin);
        cmd.env("PATH", enriched_macos_path())
            .current_dir(req.workspace_dir)
            .args([
                "--dangerously-skip-permissions",
                "--mode",
                "auto",
                "--output-format",
                "stream-json",
                "--model",
                req.model.cli_id(),
                "--effort",
                req.model.default_effort(),
            ])
            .arg("--add-dir")
            .arg(req.workspace_dir);

        for dir in req.extra_dirs {
            cmd.arg("--add-dir").arg(dir);
        }

        if let Some(cid) = req.resume_conversation_id {
            cmd.arg("--resume").arg(cid);
        }

        // Attach prompt directly (`--print=<prompt>`) as required by `agy` CLI v1.5+
        cmd.arg(format!("--print={}", req.prompt))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|source| AgyError::Spawn {
            path: self.agy_bin.display().to_string(),
            source,
        })?;

        {
            let mut guard = self.active_pid.lock().await;
            *guard = child.id();
        }

        let stdout = child.stdout.take().expect("piped stdout");
        let stderr = child.stderr.take().expect("piped stderr");

        let stderr_handle = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            let mut lines = Vec::new();
            while let Ok(Some(line)) = reader.next_line().await {
                lines.push(line);
            }
            lines.join("\n")
        });

        let mut reader = BufReader::new(stdout).lines();
        let mut conversation_id: Option<String> = req.resume_conversation_id.map(str::to_string);
        let mut final_response = String::new();
        let mut duration_seconds = 0.0;
        let mut result_status: Option<String> = None;

        while let Ok(Some(line)) = reader.next_line().await {
            let trimmed = line.trim();
            if trimmed.is_empty() || !trimmed.starts_with('{') {
                continue;
            }
            if let Some(parsed) = parse_stream_json_line(trimmed) {
                match parsed {
                    StreamEvent::Init { conv_id } => {
                        conversation_id = Some(conv_id.clone());
                        on_event(AgyProgressEvent::ConversationInitialized {
                            job_id: req.job_id.to_string(),
                            conversation_id: conv_id,
                        });
                    }
                    StreamEvent::Step {
                        step_index,
                        step_type,
                        text_delta,
                    } => {
                        if let Some(txt) = text_delta {
                            if !txt.trim().is_empty() {
                                on_event(AgyProgressEvent::AgentDelta {
                                    job_id: req.job_id.to_string(),
                                    step_index,
                                    step_type,
                                    text: txt,
                                });
                            }
                        }
                    }
                    StreamEvent::Result {
                        conv_id,
                        status,
                        response,
                        duration,
                    } => {
                        if conv_id.is_some() {
                            conversation_id = conv_id;
                        }
                        result_status = Some(status);
                        final_response = response;
                        duration_seconds = duration;
                    }
                }
            }
        }

        let status = child.wait().await.map_err(|e| {
            AgyError::Failed(AgyFailure::Other {
                detail: Some(e.to_string()),
            })
        })?;
        let was_active = {
            let mut guard = self.active_pid.lock().await;
            guard.take().is_some()
        };
        let stderr_text = stderr_handle.await.unwrap_or_default();

        if !was_active && !status.success() {
            return Err(AgyError::Cancelled);
        }

        if !status.success() || matches!(result_status.as_deref(), Some(s) if s != "SUCCESS") {
            let raw = if stderr_text.trim().is_empty() {
                format!(
                    "agy finished with status {:?} / {:?}",
                    status.code(),
                    result_status
                )
            } else {
                stderr_text.trim().to_string()
            };
            tracing::warn!(raw = %raw, "agy turn failed");
            let failure = if stderr_text.trim().is_empty() {
                AgyFailure::Other {
                    detail: Some(format!(
                        "agy endete ohne Ergebnis (Exit-Code {}, Status {})",
                        status.code().map_or("–".to_string(), |c| c.to_string()),
                        result_status.as_deref().unwrap_or("–")
                    )),
                }
            } else {
                classify_agy_failure(&raw, Local::now())
            };
            on_event(AgyProgressEvent::Failed {
                job_id: req.job_id.to_string(),
                error: failure.to_string(),
            });
            return Err(AgyError::Failed(failure));
        }

        on_event(AgyProgressEvent::Completed {
            job_id: req.job_id.to_string(),
            conversation_id: conversation_id.clone(),
            duration_seconds,
        });

        Ok(AgyTurnOutcome {
            conversation_id,
            response_text: final_response,
            duration_seconds,
        })
    }
}

#[derive(Debug, PartialEq)]
pub enum StreamEvent {
    Init {
        conv_id: String,
    },
    Step {
        step_index: u32,
        step_type: String,
        text_delta: Option<String>,
    },
    Result {
        conv_id: Option<String>,
        status: String,
        response: String,
        duration: f64,
    },
}

#[derive(Deserialize)]
struct RawEnvelope {
    event: String,
    conversation_id: Option<String>,
    step_update: Option<RawStepUpdate>,
    result: Option<RawResult>,
}

#[derive(Deserialize)]
struct RawStepUpdate {
    step_index: Option<u32>,
    step_type: Option<String>,
    text_delta: Option<String>,
}

#[derive(Deserialize)]
struct RawResult {
    conversation_id: Option<String>,
    status: Option<String>,
    response: Option<String>,
    duration_seconds: Option<f64>,
}

pub fn parse_stream_json_line(line: &str) -> Option<StreamEvent> {
    let env: RawEnvelope = serde_json::from_str(line).ok()?;
    match env.event.as_str() {
        "init" => Some(StreamEvent::Init {
            conv_id: env.conversation_id?,
        }),
        "step_update" => {
            let s = env.step_update?;
            Some(StreamEvent::Step {
                step_index: s.step_index.unwrap_or(0),
                step_type: s.step_type.unwrap_or_else(|| "step".to_string()),
                text_delta: s.text_delta,
            })
        }
        "result" => {
            let r = env.result?;
            Some(StreamEvent::Result {
                conv_id: r.conversation_id.or(env.conversation_id),
                status: r.status.unwrap_or_else(|| "SUCCESS".to_string()),
                response: r.response.unwrap_or_default(),
                duration: r.duration_seconds.unwrap_or(0.0),
            })
        }
        _ => None,
    }
}

pub fn parse_agy_usage(raw_output: &str) -> Vec<QuotaLine> {
    // Strip ANSI spinner sequences and parse table lines like:
    // Gemini Models          Weekly Limit Remaining     36%   2026-12-20 02:59 CET
    let ansi_re = Regex::new(r"\x1b\[[0-9;]*[A-Za-z]").expect("valid ansi regex");
    let clean = ansi_re.replace_all(raw_output, "");
    let line_re = Regex::new(
        r"(?m)^\s*(Gemini Models|Claude and GPT models)\s+(Weekly Limit Remaining|Five Hour Limit Remaining)\s+(\d+)%\s*(.*)$",
    )
    .expect("valid usage regex");

    let mut out = Vec::new();
    for cap in line_re.captures_iter(&clean) {
        let pct = cap[3].parse::<u8>().unwrap_or(0);
        let reset = cap
            .get(4)
            .map(|m| m.as_str().trim().to_string())
            .filter(|s| !s.is_empty());
        out.push(QuotaLine {
            family: cap[1].to_string(),
            window: cap[2].replace(" Limit Remaining", ""),
            remaining_percent: pct,
            resets_at: reset,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_agy_v1_5_stream_json_events() {
        let init_line = r#"{"event":"init","conversation_id":"f5d5bc34-8d99-4b21-b875-f6374b5ca3e6","init":{"model":"gemini-4-neon-high"}}"#;
        assert_eq!(
            parse_stream_json_line(init_line),
            Some(StreamEvent::Init {
                conv_id: "f5d5bc34-8d99-4b21-b875-f6374b5ca3e6".to_string()
            })
        );

        let step_line = r#"{"event":"step_update","step_update":{"conversation_id":"f5d5bc34","step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"Synthesizing 125 BPM bassline"}}"#;
        assert_eq!(
            parse_stream_json_line(step_line),
            Some(StreamEvent::Step {
                step_index: 1,
                step_type: "agent_response".to_string(),
                text_delta: Some("Synthesizing 125 BPM bassline".to_string()),
            })
        );

        let result_line = r#"{"event":"result","result":{"conversation_id":"f5d5bc34","status":"SUCCESS","response":"Done","duration_seconds":12.4}}"#;
        assert_eq!(
            parse_stream_json_line(result_line),
            Some(StreamEvent::Result {
                conv_id: Some("f5d5bc34".to_string()),
                status: "SUCCESS".to_string(),
                response: "Done".to_string(),
                duration: 12.4,
            })
        );
    }

    #[test]
    fn parses_agy_usage_quota_lines() {
        let sample = "Quota:\n\
            Gemini Models          Weekly Limit Remaining     36%   2026-12-20 02:59 CET\n\
            Gemini Models          Five Hour Limit Remaining  65%   2026-12-15 07:06 CET\n";
        let q = parse_agy_usage(sample);
        assert_eq!(q.len(), 2);
        assert_eq!(q[0].family, "Gemini Models");
        assert_eq!(q[0].window, "Weekly");
        assert_eq!(q[0].remaining_percent, 36);
        assert_eq!(q[1].remaining_percent, 65);
    }

    use chrono::TimeZone;

    fn at(h: u32, m: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 12, 19, h, m, 0)
            .single()
            .expect("unambiguous local time")
    }

    const REAL_QUOTA_ERROR: &str = r#"error: Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 13h21m55s. AGY_ERROR: {"short_error":"RESOURCE_EXHAUSTED (code 429): Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 13h21m55s.","status":"RESOURCE_EXHAUSTED","error_code":429,"code_kind":"http","retryable":true,"error_id":"fcf218e1-762f-4dc5-ad98-8a3492de0caf-1"}"#;

    #[test]
    fn real_quota_error_becomes_a_friendly_message_with_reset_time() {
        let f = classify_agy_failure(REAL_QUOTA_ERROR, at(0, 0));
        assert_eq!(
            f,
            AgyFailure::QuotaExhausted {
                resets_in: Some("13 Std. 22 Min.".to_string()),
                resets_at: Some("13:22 Uhr".to_string()),
            }
        );
        let msg = AgyError::Failed(f).to_string();
        assert!(msg.starts_with("Dein Antigravity-Kontingent ist aufgebraucht."));
        assert!(msg.contains("in 13 Std. 22 Min."));
        assert!(
            !msg.contains("AGY_ERROR"),
            "raw JSON must not reach the user: {msg}"
        );
        assert!(!msg.contains("RESOURCE_EXHAUSTED"));
    }

    #[test]
    fn quota_reset_after_midnight_says_tomorrow() {
        let f = classify_agy_failure(REAL_QUOTA_ERROR, at(23, 0));
        match f {
            AgyFailure::QuotaExhausted { resets_at, .. } => {
                assert_eq!(resets_at.as_deref(), Some("morgen um 12:22 Uhr"));
            }
            other => panic!("expected quota, got {other:?}"),
        }
    }

    #[test]
    fn quota_without_reset_hint_still_reads_well() {
        let f = classify_agy_failure("quota exceeded", at(10, 0));
        let msg = f.to_string();
        assert!(msg.starts_with("Dein Antigravity-Kontingent ist aufgebraucht. Bis dahin"));
    }

    #[test]
    fn wait_formatting() {
        assert_eq!(format_wait(30), "1 Min.");
        assert_eq!(format_wait(3600), "1 Std.");
        assert_eq!(format_wait(90_000), "1 Tag 1 Std.");
        assert_eq!(parse_reset_seconds("Resets in 45m."), Some(2700));
        assert_eq!(
            parse_reset_seconds("Resets in 2d3h"),
            Some(2 * 86_400 + 3 * 3600)
        );
        assert_eq!(parse_reset_seconds("no hint here"), None);
    }

    #[test]
    fn other_status_codes_map_to_their_cases() {
        let now = at(9, 0);
        let mk = |status: &str, code: u16| {
            format!(
                r#"error: x AGY_ERROR: {{"short_error":"x","status":"{status}","error_code":{code}}}"#
            )
        };
        assert_eq!(
            classify_agy_failure(&mk("UNAUTHENTICATED", 401), now),
            AgyFailure::NotSignedIn
        );
        assert_eq!(
            classify_agy_failure(&mk("PERMISSION_DENIED", 403), now),
            AgyFailure::NoAccess
        );
        assert_eq!(
            classify_agy_failure(&mk("UNAVAILABLE", 503), now),
            AgyFailure::ServiceUnavailable
        );
        assert_eq!(
            classify_agy_failure(&mk("DEADLINE_EXCEEDED", 504), now),
            AgyFailure::Network
        );
        assert_eq!(
            classify_agy_failure("dial tcp: lookup api: no such host", now),
            AgyFailure::Network
        );
    }

    #[test]
    fn unknown_failures_keep_one_short_detail_line() {
        let now = at(9, 0);
        let raw = r#"error: boom AGY_ERROR: {"short_error":"INVALID_ARGUMENT (code 400): bad model","status":"INVALID_ARGUMENT","error_code":400}"#;
        let msg = classify_agy_failure(raw, now).to_string();
        assert_eq!(
            msg,
            "Antigravity konnte das Werk nicht fertigstellen. Bitte erneut versuchen. \
             (Details: INVALID_ARGUMENT (code 400): bad model)"
        );
        let msg = classify_agy_failure("line one\npanic: something odd\n", now).to_string();
        assert!(msg.ends_with("(Details: panic: something odd)"));
    }

    #[test]
    fn a_broken_agy_error_block_never_reaches_the_banner() {
        let raw = "error: Something odd. AGY_ERROR: {\"short_error\": truncated";
        let msg = classify_agy_failure(raw, at(9, 0)).to_string();
        assert!(msg.ends_with("(Details: error: Something odd.)"), "{msg}");
    }

    #[test]
    fn spawn_and_cancel_messages_are_german() {
        let e = AgyError::Spawn {
            path: "/x/agy".to_string(),
            source: std::io::Error::from(std::io::ErrorKind::NotFound),
        };
        assert!(e.to_string().contains("nicht installiert"));
        assert_eq!(
            AgyError::Cancelled.to_string(),
            "Die Erstellung wurde abgebrochen."
        );
    }
}
