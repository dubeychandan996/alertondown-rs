# AlertOnDown Rust SDK (`alertondown`)

Lightweight Rust SDK for [AlertOnDown.com](https://alertondown.com) — global multi-ASN uptime monitoring, dead-man's-switch cron heartbeats, CI/CD deploy markers, and free edge diagnostics.

## Usage

Add to `Cargo.toml`:

```toml
[dependencies]
alertondown = { git = "https://github.com/dubeychandan996/alertondown-rs", tag = "v1.0.0" }
```

### Dead-Man's-Switch Cron Wrapper (No API Key Required)

```rust
use alertondown::Heartbeat;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let hb = Heartbeat::new("hb_your_monitor_token");
    hb.wrap(|| -> Result<(), String> {
        // Automatically pings /start, records runtime durationMs on Ok,
        // or triggers an immediate /fail incident on Err.
        Ok(())
    })?;
    Ok(())
}
```

### Deploy Markers & Free Edge Diagnostics

```rust
use alertondown::Client;

let client = Client::new(""); // reads ALERTONDOWN_API_KEY
let headers = client.check_tool("headers", "https://alertondown.com")?;
```

## Links

- Free Plan (25 Monitors): [alertondown.com](https://alertondown.com)
- Docs: [alertondown.com/docs/api](https://alertondown.com/docs/api)
