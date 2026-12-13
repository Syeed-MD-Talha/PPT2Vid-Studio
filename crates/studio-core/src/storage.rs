use crate::domain::*;
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn hash(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(bytes.as_ref()))
}
pub fn hash_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(hex::encode(digest.finalize()))
}
#[derive(Clone)]
pub struct Store {
    pub root: PathBuf,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub project_id: String,
    pub kind: String,
    pub status: String,
    pub stage: String,
    pub completed: usize,
    pub total: usize,
    pub message: String,
}
#[derive(Serialize)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub updated_at: u64,
    pub slide_count: usize,
    pub last_export: Option<String>,
}
impl Store {
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        fs::create_dir_all(root.as_ref().join("projects"))?;
        let store = Self {
            root: root.as_ref().to_path_buf(),
        };
        store
            .db()?
            .execute_batch(include_str!("../../../migrations/001_initial.sql"))?;
        Ok(store)
    }
    fn db(&self) -> Result<Connection> {
        let c = Connection::open(self.root.join("database.sqlite"))?;
        c.busy_timeout(std::time::Duration::from_secs(10))?;
        Ok(c)
    }
    pub fn recover(&self) -> Result<()> {
        self.db()?.execute("UPDATE jobs SET status='interrupted',message='Application closed during processing. Completed audio is preserved; retry the operation.',updated_at=? WHERE status IN ('queued','running')",[now()])?;
        Ok(())
    }
    pub fn project_dir(&self, id: &str) -> Result<PathBuf> {
        uuid::Uuid::parse_str(id).context("Invalid project ID")?;
        Ok(self.root.join("projects").join(id))
    }
    pub fn create(&self, title: &str) -> Result<Project> {
        let title = title.trim();
        ensure!(
            !title.is_empty() && title.chars().count() <= 120,
            "Project name must have 1–120 characters"
        );
        let p = Project {
            schema_version: 1,
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            created_at: now(),
            updated_at: now(),
            source: None,
            source_sha256: None,
            slides: vec![],
            settings: crate::preferences::load(&self.root)?,
            last_export: None,
        };
        fs::create_dir_all(self.project_dir(&p.id)?)?;
        self.save(&p)?;
        Ok(p)
    }
    pub fn save(&self, p: &Project) -> Result<()> {
        ensure!(
            p.schema_version == 1 && p.slides.len() <= 50,
            "Unsupported project schema or slide count"
        );
        let json = serde_json::to_string(p)?;
        self.db()?.execute("INSERT INTO projects(id,title,created_at,updated_at,document_json) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET title=excluded.title,updated_at=excluded.updated_at,document_json=excluded.document_json",params![p.id,p.title,p.created_at,now(),json])?;
        // SQLite transaction is authoritative; portable snapshot is replaced atomically.
        let dir = self.project_dir(&p.id)?;
        fs::create_dir_all(&dir)?;
        let temp = dir.join("project.json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(p)?)?;
        fs::rename(temp, dir.join("project.json"))?;
        Ok(())
    }
    pub fn load(&self, id: &str) -> Result<Project> {
        self.project_dir(id)?;
        let json: String = self
            .db()?
              .query_row("SELECT document_json FROM projects WHERE id=? AND NOT EXISTS (SELECT 1 FROM project_trash WHERE project_id=projects.id)", [id], |r| {
                r.get(0)
            })
            .context("Project not found")?;
        let mut p: Project = serde_json::from_str(&json)?;
        p.updated_at = now();
        Ok(p)
    }
    pub fn list(&self) -> Result<Vec<Summary>> {
        let db = self.db()?;
        let mut q = db.prepare("SELECT document_json FROM projects WHERE NOT EXISTS (SELECT 1 FROM project_trash WHERE project_id=projects.id) ORDER BY updated_at DESC")?;
        let results = q
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|r| {
                let p: Project = serde_json::from_str(&r?)?;
                Ok(Summary {
                    id: p.id,
                    title: p.title,
                    updated_at: p.updated_at,
                    slide_count: p.slides.len(),
                    last_export: p.last_export,
                })
            })
            .collect();
        results
    }
    pub fn trash(&self, id: &str) -> Result<()> {
        self.load(id)?;
        self.db()?.execute(
            "INSERT INTO project_trash(project_id,deleted_at) VALUES(?,?)",
            params![id, now()],
        )?;
        Ok(())
    }
    pub fn trashed(&self) -> Result<Vec<Summary>> {
        let db = self.db()?;
        let mut q=db.prepare("SELECT p.document_json FROM projects p JOIN project_trash t ON t.project_id=p.id ORDER BY t.deleted_at DESC")?;
        let results = q
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|r| {
                let p: Project = serde_json::from_str(&r?)?;
                Ok(Summary {
                    id: p.id,
                    title: p.title,
                    updated_at: p.updated_at,
                    slide_count: p.slides.len(),
                    last_export: p.last_export,
                })
            })
            .collect();
        results
    }
    pub fn restore(&self, id: &str) -> Result<()> {
        self.project_dir(id)?;
        ensure!(
            self.db()?
                .execute("DELETE FROM project_trash WHERE project_id=?", [id])?
                == 1,
            "Project is not in Trash"
        );
        Ok(())
    }
    pub fn put_job(&self, j: &Job) -> Result<()> {
        self.db()?.execute("INSERT INTO jobs(id,project_id,kind,status,stage,completed,total,message,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?9) ON CONFLICT(id) DO UPDATE SET status=excluded.status,stage=excluded.stage,completed=excluded.completed,total=excluded.total,message=excluded.message,updated_at=excluded.updated_at",params![j.id,j.project_id,j.kind,j.status,j.stage,j.completed,j.total,j.message,now()])?;
        Ok(())
    }
    pub fn job(&self, id: &str) -> Result<Job> {
        Ok(self.db()?.query_row(
            "SELECT id,project_id,kind,status,stage,completed,total,message FROM jobs WHERE id=?",
            [id],
            |r| {
                Ok(Job {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    kind: r.get(2)?,
                    status: r.get(3)?,
                    stage: r.get(4)?,
                    completed: r.get(5)?,
                    total: r.get(6)?,
                    message: r.get(7)?,
                })
            },
        )?)
    }
    pub fn record_export(&self, id: &str, path: &Path) -> Result<()> {
        self.db()?.execute(
            "INSERT INTO exports(id,project_id,path,sha256,created_at) VALUES(?,?,?,?,?)",
            params![
                uuid::Uuid::new_v4().to_string(),
                id,
                path.to_string_lossy(),
                hash_file(path)?,
                now()
            ],
        )?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn trash_hides_projects_and_restore_preserves_files_and_settings() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let store = super::Store::open(&root).unwrap();
        let p = store.create("Delete me").unwrap();
        let other = store.create("Keep me").unwrap();
        let asset = store.project_dir(&p.id).unwrap().join("keep.txt");
        std::fs::write(&asset, "saved asset").unwrap();
        store.trash(&p.id).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        assert_eq!(store.list().unwrap()[0].id, other.id);
        assert!(store.load(&p.id).is_err());
        assert!(asset.is_file());
        assert_eq!(store.trashed().unwrap().len(), 1);
        let reopened = super::Store::open(&root).unwrap();
        reopened.restore(&p.id).unwrap();
        assert_eq!(reopened.list().unwrap().len(), 2);
        assert_eq!(reopened.load(&p.id).unwrap().title, p.title);
        assert!(reopened.trashed().unwrap().is_empty());
        assert!(reopened.trash("../outside").is_err());
    }
    #[test]
    fn projects_survive_reopen_and_jobs_recover() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let store = super::Store::open(&root).unwrap();
        let p = store.create("Durable project").unwrap();
        let job = super::Job {
            id: "job".into(),
            project_id: p.id.clone(),
            kind: "tts".into(),
            status: "running".into(),
            stage: "voice".into(),
            completed: 1,
            total: 5,
            message: String::new(),
        };
        store.put_job(&job).unwrap();
        drop(store);
        let reopened = super::Store::open(root).unwrap();
        reopened.recover().unwrap();
        assert_eq!(reopened.load(&p.id).unwrap().title, p.title);
        assert_eq!(reopened.job("job").unwrap().status, "interrupted");
        assert!(reopened.project_dir("../evil").is_err());
    }
}
