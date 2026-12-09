#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args_os()
        .skip(1)
        .map(|argument| {
            argument
                .into_string()
                .map_err(|_| anyhow::anyhow!("Native host argument is not Unicode"))
        })
        .collect::<anyhow::Result<_>>()?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(harbor_vault::native_messaging::proxy(
        &harbor_vault::native_messaging::default_scope()?,
        &harbor_vault::native_messaging::Announcement::from_args(&args),
        tokio::io::stdin(),
        tokio::io::stdout(),
    ));
    // Browser stdin can still be blocked after the host disconnects.
    runtime.shutdown_background();
    result
}

#[cfg(not(target_os = "windows"))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("The native messaging proxy is currently available on Windows")
}
