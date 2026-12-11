use rmcp::schemars;
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::{mpsc, oneshot},
    time::timeout,
};

const HISTORY: usize = 65536;
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Exec {
    /// Shell command. Runs with the Linux account's privileges.
    pub command: String,
    #[serde(default)]
    pub background: bool,
    /// Wall clock budget, up to 600 seconds.
    pub timeout_secs: Option<u64>,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Status,
    Cancel,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub id: String,
    pub action: Action,
    pub offset: Option<u64>,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Session {
    /// Omit for a new shell. Use the returned id for subsequent lines.
    pub id: Option<String>,
    pub input: String,
}

#[derive(Default)]
struct Output {
    bytes: VecDeque<u8>,
    total: u64,
    done: Option<String>,
    exit: Option<i32>,
}
type Shared = Arc<Mutex<Output>>;
struct Job {
    output: Shared,
    input: Option<mpsc::Sender<String>>,
    stop: Option<oneshot::Sender<()>>,
}
#[derive(Clone)]
pub struct Jobs {
    work: PathBuf,
    data: Arc<Mutex<HashMap<String, Job>>>,
}
type Reply = Result<String, String>;

async fn drain(mut pipe: impl AsyncRead + Unpin, output: Shared) {
    let mut buf = [0; 4096];
    while let Ok(n) = pipe.read(&mut buf).await {
        if n == 0 {
            break;
        }
        let mut out = output.lock().unwrap();
        let drop_count = (out.bytes.len() + n).saturating_sub(HISTORY);
        out.bytes.drain(..drop_count);
        out.bytes.extend(&buf[..n]);
        out.total += n as u64;
    }
}
fn snapshot(id: &str, output: &Shared, offset: u64) -> String {
    let out = output.lock().unwrap();
    let first = out.total - out.bytes.len() as u64;
    let bytes = out
        .bytes
        .iter()
        .skip(offset.saturating_sub(first) as usize)
        .copied()
        .collect::<Vec<_>>();
    json!({"id":id,"status":out.done.as_deref().unwrap_or("running"),"exit":out.exit,"next_offset":out.total,"truncated":offset<first,"output":String::from_utf8_lossy(&bytes)}).to_string()
}
impl Jobs {
    pub fn new(work: &Path) -> Self {
        Self {
            work: work.to_owned(),
            data: Default::default(),
        }
    }
    pub fn query(&self, q: Query) -> Reply {
        let mut jobs = self.data.lock().unwrap();
        let job = jobs.get_mut(&q.id).ok_or("Unknown or expired job")?;
        if matches!(q.action, Action::Cancel) {
            if let Some(stop) = job.stop.take() {
                let _ = stop.send(());
            }
        }
        Ok(snapshot(&q.id, &job.output, q.offset.unwrap_or(0)))
    }
    pub async fn session(&self, s: Session) -> Reply {
        let id = match s.id {
            Some(id) => id,
            None => self.start(None, 900)?.0,
        };
        let data = self.data.lock().unwrap();
        let job = data.get(&id).ok_or("Unknown session")?;
        job.input
            .as_ref()
            .ok_or("Not a shell session")?
            .try_send(s.input)
            .map_err(|_| "Session closed or busy")?;
        Ok(json!({"id":id,"message":"Input queued. Read output with jobs."}).to_string())
    }
    pub async fn exec(&self, e: Exec) -> Reply {
        let (id, output, done) =
            self.start(Some(e.command), e.timeout_secs.unwrap_or(30).clamp(1, 600))?;
        if !e.background {
            let _ = done.await;
        }
        let text = snapshot(&id, &output, 0);
        let s = output.lock().unwrap();
        if !e.background && s.exit != Some(0) {
            Err(text)
        } else {
            Ok(text)
        }
    }
    fn start(
        &self,
        command: Option<String>,
        seconds: u64,
    ) -> Result<(String, Shared, oneshot::Receiver<()>), String> {
        let mut jobs = self.data.lock().unwrap();
        if jobs
            .values()
            .filter(|j| j.output.lock().unwrap().done.is_none())
            .count()
            >= 4
        {
            return Err("Four jobs already active".into());
        }
        if jobs.len() >= 16 {
            if let Some(old) = jobs
                .iter()
                .find(|(_, j)| j.output.lock().unwrap().done.is_some())
                .map(|(id, _)| id.clone())
            {
                jobs.remove(&old);
            }
        }
        let id = format!("{:032x}", rand::random::<u128>());
        let output = Shared::default();
        let mut cmd = if std::env::var_os("TERMWING_GUARDED_SHELL").is_some() {
            let me = std::env::args_os().next().ok_or("Missing program path")?;
            if !Path::new(&me).is_absolute() {
                return Err("Start Termwing by absolute path for guarded shells".to_owned());
            }
            let mut child = Command::new(me);
            child.arg("__worker");
            child
        } else {
            Command::new("/bin/sh")
        };
        let home = std::env::var_os("TERMWING_SHELL_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| self.work.clone());
        if !home.is_absolute() || !home.is_dir() {
            return Err("TERMWING_SHELL_HOME must name an existing absolute directory".into());
        }
        if home != self.work && home.join("tmp").is_dir() {
            cmd.env_clear().env("TMPDIR", home.join("tmp"));
        } else {
            cmd.env_clear();
        }
        cmd.env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .env("HOME", &home)
            .env("LANG", "C.UTF-8")
            .current_dir(&self.work)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .process_group(0);
        let shell = command.is_none();
        if let Some(command) = command {
            cmd.arg("-c").arg(command).stdin(Stdio::null());
        } else {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let pid = child.id().ok_or("Missing process id")?;
        let stdout = tokio::spawn(drain(child.stdout.take().unwrap(), output.clone()));
        let stderr = tokio::spawn(drain(child.stderr.take().unwrap(), output.clone()));
        let (tx, mut rx) = mpsc::channel::<String>(8);
        let stdin = child.stdin.take().map(|mut pipe| {
            tokio::spawn(async move {
                while let Some(mut line) = rx.recv().await {
                    line.push('\n');
                    if pipe.write_all(line.as_bytes()).await.is_err() {
                        break;
                    }
                }
            })
        });
        let (stop, cancel) = oneshot::channel();
        let (done, wait) = oneshot::channel();
        jobs.insert(
            id.clone(),
            Job {
                output: output.clone(),
                input: shell.then_some(tx),
                stop: Some(stop),
            },
        );
        let result = output.clone();
        tokio::spawn(async move {
            let (status, exit) = tokio::select! {
                r=child.wait()=>match r {
                    Ok(status) if status.code().is_some()=>("exited", status.code()),
                    Ok(_)=>("signalled",None),
                    Err(_)=>("wait_failed",None),
                },
                _=tokio::time::sleep(Duration::from_secs(seconds))=>("timeout",None),
                _=cancel=>("cancelled",None),
            };
            // Each shell leads its own process group, including its pipeline.
            if pid > 1 {
                unsafe {
                    libc::kill(-(pid as i32), libc::SIGKILL);
                }
            }
            let _ = child.wait().await;
            if let Some(task) = stdin {
                task.abort()
            }
            for mut task in [stdout, stderr] {
                if timeout(Duration::from_millis(300), &mut task)
                    .await
                    .is_err()
                {
                    task.abort()
                }
            }
            let mut state = result.lock().unwrap();
            state.done = Some(status.into());
            state.exit = exit;
            let _ = done.send(());
        });
        Ok((id, output, wait))
    }
}
