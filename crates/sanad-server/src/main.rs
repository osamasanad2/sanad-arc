//! Sanad Arc server (M5 foundation, local/dev). See lib.rs + docs.

fn main() {
    let config = sanad_server::Config::from_env();
    if config.dev_token {
        eprintln!(
            "sanad-server: SANAD_TOKENS unset — local dev token enabled \
             (tenant=dev user=dev role=owner). Do not expose this beyond localhost."
        );
    }
    eprintln!(
        "sanad-server listening on http://{} (data: {})",
        config.addr,
        config.data_dir.display()
    );
    if let Err(e) = sanad_server::serve(config) {
        eprintln!("sanad-server failed: {e}");
        std::process::exit(1);
    }
}
