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
    #[error("Failed to spawn agy CLI ({path}): {source}")]
    Spawn {
        path: String,
        source: std::io::Error,
    },
    #[error("agy CLI exited with error: {0}")]
    Failed(String),
    #[error("Generation cancelled by user")]
    Cancelled,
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

        let status = child
            .wait()
            .await
            .map_err(|e| AgyError::Failed(e.to_string()))?;
        let was_active = {
            let mut guard = self.active_pid.lock().await;
            guard.take().is_some()
        };
        let stderr_text = stderr_handle.await.unwrap_or_default();

        if !was_active && !status.success() {
            return Err(AgyError::Cancelled);
        }

        if !status.success() || matches!(result_status.as_deref(), Some(s) if s != "SUCCESS") {
            let err_msg = if stderr_text.trim().is_empty() {
                format!(
                    "agy finished with status {:?} / {:?}",
                    status.code(),
                    result_status
                )
            } else {
                stderr_text.trim().to_string()
            };
            on_event(AgyProgressEvent::Failed {
                job_id: req.job_id.to_string(),
                error: err_msg.clone(),
            });
            return Err(AgyError::Failed(err_msg));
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
}
