use corro_server::db::Db;
use corro_server::jobs;
use serde_json::Value;

fn tools_display(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => corro_server::agent::tools::to_js_json(other),
    }
}

async fn scrape(rest: &[String]) -> i32 {
    let Some(store) = rest.first().filter(|s| jobs::scraper_names().contains(&s.as_str())) else {
        println!("usage: corro scrape <parma|sas|yerevancity|rateam|cba|branches|orgbranches> [category-slug ...]");
        return 1;
    };
    let db = match Db::open_default() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let args = if rest.len() > 1 { Some(rest[1..].to_vec()) } else { None };
    match jobs::run_scraper(store, &db, args).await {
        Ok(v) => {
            println!("total: {}", tools_display(&v));
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn serve_port() -> u16 {
    std::env::var("PORT").ok().and_then(|p| p.trim().parse::<u16>().ok()).unwrap_or(4000)
}

async fn up() -> i32 {
    let port = serve_port();
    let mut tunnel = match corro_server::config::env("NGROK_URL") {
        Some(url) => {
            let url = url.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string();
            match tokio::process::Command::new("ngrok")
                .args(["http", &port.to_string(), &format!("--url={url}"), "--log=stdout"])
                .stdout(std::process::Stdio::null())
                .kill_on_drop(true)
                .spawn()
            {
                Ok(child) => {
                    corro_server::ops::set_tunnel(Some(format!("https://{url}")));
                    corro_server::ops::info("server", format!("ngrok tunnel https://{url} to localhost:{port}"));
                    Some(child)
                }
                Err(e) => {
                    corro_server::ops::warn("server", format!("ngrok did not start ({e}); continuing without the tunnel"));
                    None
                }
            }
        }
        None => None,
    };
    let code = tokio::select! {
        r = corro_server::server::serve(port) => match r {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        r = jobs::scheduler() => match r {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        _ = tokio::signal::ctrl_c() => 0,
    };
    if let Some(child) = tunnel.as_mut() {
        let _ = child.kill().await;
    }
    code
}

#[tokio::main]
async fn main() {
    corro_server::config::load_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("serve");
    let code = match cmd {
        "up" => up().await,
        "serve" => {
            match corro_server::server::serve(serve_port()).await {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        "schedule" => match jobs::scheduler().await {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        "scrape" => scrape(&args[1..]).await,
        _ => {
            println!("usage: corro [up|serve|schedule|scrape <name> [args]]");
            1
        }
    };
    std::process::exit(code);
}
