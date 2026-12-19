use chrono::Utc;
use klangbild_core::errors::{describe_io_error, with_detail};
use klangbild_core::{ArtworkAsset, ProjectRecord, QaReport, ReferenceDna, StudioMode, TakeRecord};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("{}", sqlite_message(.0))]
    Sqlite(#[from] rusqlite::Error),
    #[error("Ein gespeichertes Werk ist beschädigt und konnte nicht gelesen werden.")]
    Json(#[from] serde_json::Error),
    #[error("Die Werkbibliothek konnte eine Datei nicht lesen oder speichern: {}.", describe_io_error(.0))]
    Io(#[from] std::io::Error),
    #[error("Dieses Werk wurde nicht gefunden – vielleicht wurde es inzwischen gelöscht.")]
    ProjectNotFound(String),
}

fn sqlite_message(err: &rusqlite::Error) -> String {
    use rusqlite::ErrorCode;
    match err.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
            "Die Werkbibliothek ist gerade gesperrt. Läuft klangbild vielleicht zweimal? \
             Bitte kurz warten und erneut versuchen."
                .to_string()
        }
        Some(ErrorCode::DiskFull) => {
            "Die Werkbibliothek kann nicht speichern – der Speicherplatz ist voll.".to_string()
        }
        Some(ErrorCode::ReadOnly | ErrorCode::PermissionDenied | ErrorCode::CannotOpen) => {
            "Auf die Werkbibliothek kann nicht zugegriffen werden. Bitte die Zugriffsrechte \
             für ~/Library/Application Support/io.celox.klangbild prüfen."
                .to_string()
        }
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
            "Die Werkbibliothek ist beschädigt. Bitte eine Sicherung der Datei \
             ~/Library/Application Support/io.celox.klangbild wiederherstellen."
                .to_string()
        }
        _ => with_detail(
            "Die Werkbibliothek konnte nicht gelesen oder gespeichert werden.",
            Some(&err.to_string()),
        ),
    }
}

#[derive(Debug, Clone)]
pub struct NewProjectInput<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub source_kind: &'a str,
    pub source_origin: &'a str,
    pub reference_audio_path: Option<&'a str>,
    pub reference_image_path: Option<&'a str>,
    pub reference_dna: Option<&'a ReferenceDna>,
}

#[derive(Debug, Clone)]
pub struct NewTakeInput<'a> {
    pub project_id: &'a str,
    pub label: &'a str,
    pub mode: StudioMode,
    pub model: &'a str,
    pub twin_fidelity: u8,
    pub prompt_summary: &'a str,
    pub agy_conversation_id: Option<&'a str>,
    pub wav_path: Option<&'a str>,
    pub m4a_path: Option<&'a str>,
    pub intro_clip_path: Option<&'a str>,
    pub qa_report: Option<&'a QaReport>,
    pub artworks: &'a [ArtworkAsset],
}

#[derive(Debug, Clone)]
pub struct StudioLibrary {
    db_path: PathBuf,
    projects_dir: PathBuf,
}

impl StudioLibrary {
    pub fn open(base_dir: &Path) -> Result<Self, LibraryError> {
        std::fs::create_dir_all(base_dir)?;
        let projects_dir = base_dir.join("projects");
        std::fs::create_dir_all(&projects_dir)?;
        let db_path = base_dir.join("klangbild.sqlite3");
        let lib = Self {
            db_path,
            projects_dir,
        };
        lib.init_schema()?;
        Ok(lib)
    }

    pub fn projects_dir(&self) -> &Path {
        &self.projects_dir
    }

    pub fn prepare_take_dir(
        &self,
        project_id: &str,
        take_number: u32,
    ) -> Result<PathBuf, LibraryError> {
        let dir = self
            .projects_dir
            .join(project_id)
            .join(format!("take_{take_number:02}"));
        std::fs::create_dir_all(dir.join("artwork"))?;
        Ok(dir)
    }

    fn conn(&self) -> Result<Connection, LibraryError> {
        let conn = Connection::open(&self.db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(conn)
    }

    fn init_schema(&self) -> Result<(), LibraryError> {
        let conn = self.conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                source_kind TEXT NOT NULL,
                source_origin TEXT NOT NULL,
                reference_audio_path TEXT,
                reference_image_path TEXT,
                reference_dna_json TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS takes (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                take_number INTEGER NOT NULL,
                label TEXT NOT NULL,
                mode TEXT NOT NULL,
                model TEXT NOT NULL,
                twin_fidelity INTEGER NOT NULL,
                prompt_summary TEXT NOT NULL,
                agy_conversation_id TEXT,
                wav_path TEXT,
                m4a_path TEXT,
                intro_clip_path TEXT,
                qa_report_json TEXT,
                artworks_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_takes_project ON takes(project_id, take_number);",
        )?;
        Ok(())
    }

    pub fn create_project(
        &self,
        input: NewProjectInput<'_>,
    ) -> Result<ProjectRecord, LibraryError> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let dna_json = input.reference_dna.map(serde_json::to_string).transpose()?;

        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO projects (
                id, title, artist, source_kind, source_origin,
                reference_audio_path, reference_image_path, reference_dna_json,
                created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                input.title,
                input.artist,
                input.source_kind,
                input.source_origin,
                input.reference_audio_path,
                input.reference_image_path,
                dna_json,
                now,
                now
            ],
        )?;
        std::fs::create_dir_all(self.projects_dir.join(&id))?;
        self.get_project(&id)
    }

    pub fn insert_take(&self, input: NewTakeInput<'_>) -> Result<TakeRecord, LibraryError> {
        let conn = self.conn()?;
        let next_num: u32 = conn.query_row(
            "SELECT COALESCE(MAX(take_number), 0) + 1 FROM takes WHERE project_id = ?1",
            params![input.project_id],
            |row| row.get(0),
        )?;

        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let mode_json = serde_json::to_string(&input.mode)?;
        let qa_json = input.qa_report.map(serde_json::to_string).transpose()?;
        let art_json = serde_json::to_string(input.artworks)?;

        conn.execute(
            "INSERT INTO takes (
                id, project_id, take_number, label, mode, model, twin_fidelity,
                prompt_summary, agy_conversation_id, wav_path, m4a_path, intro_clip_path,
                qa_report_json, artworks_json, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                id,
                input.project_id,
                next_num,
                input.label,
                mode_json,
                input.model,
                i64::from(input.twin_fidelity),
                input.prompt_summary,
                input.agy_conversation_id,
                input.wav_path,
                input.m4a_path,
                input.intro_clip_path,
                qa_json,
                art_json,
                now
            ],
        )?;
        conn.execute(
            "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
            params![now, input.project_id],
        )?;

        Ok(TakeRecord {
            id,
            project_id: input.project_id.to_string(),
            take_number: next_num,
            label: input.label.to_string(),
            mode: input.mode,
            model: input.model.to_string(),
            twin_fidelity: input.twin_fidelity,
            prompt_summary: input.prompt_summary.to_string(),
            agy_conversation_id: input.agy_conversation_id.map(str::to_string),
            wav_path: input.wav_path.map(str::to_string),
            m4a_path: input.m4a_path.map(str::to_string),
            intro_clip_path: input.intro_clip_path.map(str::to_string),
            qa_report: input.qa_report.cloned(),
            artworks: input.artworks.to_vec(),
            created_at: now,
        })
    }

    pub fn rename_project(&self, project_id: &str, title: &str) -> Result<(), LibraryError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE projects SET title = ?1, updated_at = ?2 WHERE id = ?3",
            params![title, Utc::now().to_rfc3339(), project_id],
        )?;
        Ok(())
    }

    pub fn next_take_number(&self, project_id: &str) -> Result<u32, LibraryError> {
        let conn = self.conn()?;
        let n: u32 = conn.query_row(
            "SELECT COALESCE(MAX(take_number), 0) + 1 FROM takes WHERE project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )?;
        Ok(n)
    }

    pub fn get_project(&self, project_id: &str) -> Result<ProjectRecord, LibraryError> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, title, artist, source_kind, source_origin,
                    reference_audio_path, reference_image_path, reference_dna_json,
                    created_at, updated_at
             FROM projects WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![project_id])?;
        let row = rows
            .next()?
            .ok_or_else(|| LibraryError::ProjectNotFound(project_id.to_string()))?;

        let dna_str: Option<String> = row.get(7)?;
        let reference_dna = dna_str.as_deref().map(serde_json::from_str).transpose()?;
        let takes = self.takes_for_project(&conn, project_id)?;

        Ok(ProjectRecord {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            source_kind: row.get(3)?,
            source_origin: row.get(4)?,
            reference_audio_path: row.get(5)?,
            reference_image_path: row.get(6)?,
            reference_dna,
            takes,
            created_at: row.get(8)?,
            updated_at: row.get(9)?,
        })
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectRecord>, LibraryError> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare("SELECT id FROM projects ORDER BY updated_at DESC")?;
        let ids: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);
        drop(conn);

        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.push(self.get_project(&id)?);
        }
        Ok(out)
    }

    pub fn delete_project(&self, project_id: &str) -> Result<(), LibraryError> {
        let conn = self.conn()?;
        conn.execute("DELETE FROM projects WHERE id = ?1", params![project_id])?;
        let p_dir = self.projects_dir.join(project_id);
        if p_dir.exists() {
            std::fs::remove_dir_all(p_dir)?;
        }
        Ok(())
    }

    fn takes_for_project(
        &self,
        conn: &Connection,
        project_id: &str,
    ) -> Result<Vec<TakeRecord>, LibraryError> {
        let mut stmt = conn.prepare(
            "SELECT id, project_id, take_number, label, mode, model, twin_fidelity,
                    prompt_summary, agy_conversation_id, wav_path, m4a_path, intro_clip_path,
                    qa_report_json, artworks_json, created_at
             FROM takes WHERE project_id = ?1 ORDER BY take_number ASC",
        )?;
        let mut rows = stmt.query(params![project_id])?;
        let mut list = Vec::new();
        while let Some(r) = rows.next()? {
            let mode_str: String = r.get(4)?;
            let mode: StudioMode = serde_json::from_str(&mode_str)?;
            let qa_str: Option<String> = r.get(12)?;
            let qa_report: Option<QaReport> =
                qa_str.as_deref().map(serde_json::from_str).transpose()?;
            let art_str: String = r.get(13)?;
            let artworks: Vec<ArtworkAsset> = serde_json::from_str(&art_str)?;
            let tf: i64 = r.get(6)?;

            list.push(TakeRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                take_number: r.get(2)?,
                label: r.get(3)?,
                mode,
                model: r.get(5)?,
                twin_fidelity: tf.clamp(0, 100) as u8,
                prompt_summary: r.get(7)?,
                agy_conversation_id: r.get(8)?,
                wav_path: r.get(9)?,
                m4a_path: r.get(10)?,
                intro_clip_path: r.get(11)?,
                qa_report,
                artworks,
                created_at: r.get(14)?,
            });
        }
        Ok(list)
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn library_errors_read_as_plain_german() {
        let nf = super::LibraryError::ProjectNotFound("abc".into()).to_string();
        assert!(nf.starts_with("Dieses Werk wurde nicht gefunden"));
        let busy = super::LibraryError::Sqlite(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(5),
            None,
        ))
        .to_string();
        assert!(busy.contains("gesperrt"), "{busy}");
    }

    use super::*;
    use klangbild_core::AspectRatio;

    #[test]
    fn persists_projects_and_sequential_takes() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let lib = StudioLibrary::open(tmp.path()).expect("open db");

        let proj = lib
            .create_project(NewProjectInput {
                title: "Midnight Riviera",
                artist: "klangbild",
                source_kind: "audio_file",
                source_origin: "/tmp/ref.m4a",
                reference_audio_path: Some("/tmp/ref.m4a"),
                reference_image_path: None,
                reference_dna: None,
            })
            .expect("create project");
        assert_eq!(proj.takes.len(), 0);

        let art = vec![ArtworkAsset {
            aspect_ratio: AspectRatio::SquareCover,
            file_path: "/tmp/cover_1x1.png".to_string(),
        }];
        let t1 = lib
            .insert_take(NewTakeInput {
                project_id: &proj.id,
                label: "Take 1",
                mode: StudioMode::SongAndArtwork,
                model: "gemini-4-neon-high",
                twin_fidelity: 85,
                prompt_summary: "Initial twin",
                agy_conversation_id: Some("conv-123"),
                wav_path: Some("/tmp/master.wav"),
                m4a_path: Some("/tmp/master.m4a"),
                intro_clip_path: None,
                qa_report: None,
                artworks: &art,
            })
            .expect("insert take 1");
        assert_eq!(t1.take_number, 1);

        let t2 = lib
            .insert_take(NewTakeInput {
                project_id: &proj.id,
                label: "Take 2 · Mehr Bass",
                mode: StudioMode::SongAndArtwork,
                model: "gemini-4-neon-high",
                twin_fidelity: 85,
                prompt_summary: "More sub punch",
                agy_conversation_id: Some("conv-123"),
                wav_path: Some("/tmp/master2.wav"),
                m4a_path: Some("/tmp/master2.m4a"),
                intro_clip_path: None,
                qa_report: None,
                artworks: &art,
            })
            .expect("insert take 2");
        assert_eq!(t2.take_number, 2);

        let loaded = lib.get_project(&proj.id).expect("reload");
        assert_eq!(loaded.takes.len(), 2);
        assert_eq!(
            loaded.takes[1].agy_conversation_id.as_deref(),
            Some("conv-123")
        );

        lib.rename_project(&proj.id, "Glass Harbour")
            .expect("rename");
        let renamed = lib.get_project(&proj.id).expect("reload renamed");
        assert_eq!(renamed.title, "Glass Harbour");
        assert_eq!(renamed.takes.len(), 2);
    }
}
