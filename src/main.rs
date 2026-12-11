mod files;
mod jobs;
mod tools;
use rmcp::ServiceExt;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if unsafe { libc::geteuid() } == 0 {
        return Err("Run as an unprivileged user".into());
    }
    let work = std::env::current_dir()?;
    tools::Tools::new(&work)?
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
