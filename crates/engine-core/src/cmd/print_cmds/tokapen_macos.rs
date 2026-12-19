//! tokapen: the child's one-sheet Mac route. The normal desktop Print dialog
//! and Print One Copy retain their own settings, drivers and fallback order.
//! No dialogs and no fallback to another queue or to another print transport.
use super::{PrintJob, Value, driver_paper_matches, json, output_by, paper_size, printing_disabled, with_spooler};
use craft_print::cups::{self, MediaSize, Queue, Server};
use std::{
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Offline,
    Changed,
    Blocked(&'static str),
    Unknown,
}

type Attempt = std::result::Result<(), Failure>;

/// Both discovery and submission use CUPS' local client tools. Do not let a
/// shadowed or missing tool select a different scheduler, queue or transport.
fn tools_available() -> bool {
    use std::os::unix::fs::PermissionsExt;
    let Some(path) = std::env::var_os("PATH") else { return false };
    ["lp", "lpstat", "lpoptions"].iter().all(|tool| {
        let first = std::env::split_paths(&path).map(|dir| dir.join(tool)).find(|path| path.is_file());
        first.is_some_and(|path| path == Path::new("/usr/bin").join(tool) && path.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0))
    })
}

fn status(args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("/usr/bin/lpstat");
    cmd.args(args).env("LC_ALL", "C").env("LANG", "C").env("SOFTWARE", "tokapen");
    let (ok, text) = output_by(cmd, Instant::now() + Duration::from_secs(3))?;
    (ok && text.lines().count() == 1).then(|| text.trim().to_owned())
}

fn local_server(scheduler: &str) -> Option<Server> {
    match scheduler {
        "/private/var/run/cupsd" | "/var/run/cupsd" => Some(Server::Unix(scheduler.into())),
        "localhost:631" | "127.0.0.1:631" => Some(Server::Tcp(([127, 0, 0, 1], 631).into())),
        // CUPS' lpstat -H may append the port to an unbracketed IPv6 address.
        "[::1]:631" | "::1:631" => Some(Server::Tcp((std::net::Ipv6Addr::LOCALHOST, 631).into())),
        _ => None,
    }
}

fn keyword(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with(['-', '.']) && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn snapshot(q: &Queue, uri: &str, stock: &MediaSize, margins: [f64; 4]) -> Option<Value> {
    if q.is_class || !q.accepting_jobs || !matches!(q.state, 3 | 4) || !keyword(&q.name) || !keyword(&stock.key) {
        return None;
    }
    let (scheme, address) = uri.split_once("://")?;
    let host = address.split(['/', '?', '#']).next()?;
    if !matches!(scheme, "usb" | "ipp" | "ipps" | "dnssd" | "socket" | "lpd") || host.is_empty() || host.chars().any(char::is_whitespace) {
        return None;
    }
    let description = format!("{} {} {}", q.name, q.info, uri).to_ascii_lowercase();
    if ["pdf", "xps", "onenote", "fax"].iter().any(|word| description.contains(word)) {
        return None;
    }
    if !driver_paper_matches((stock.width, stock.height), paper_size("a4")?) || !margins.iter().all(|m| m.is_finite() && *m >= 0.) {
        return None;
    }
    // CUPS reports [left,bottom,right,top] on portrait stock. Orientation 4
    // places the landscape PDF counterclockwise on it. The preview's origin
    // is at its top left, hence portrait bottom and left, respectively.
    let [left, bottom, right, top] = margins;
    let (w, h) = (stock.height - bottom - top, stock.width - left - right);
    if w <= 0. || h <= 0. {
        return None;
    }
    // Compare devices even if the queue name was reused. The URI may contain
    // credentials or a serial number and must never reach the command result.
    Some(json!({
        "printer":q.name,"device":blake3::hash(uri.as_bytes()).to_hex().as_str(),"media":stock.key,
        "paper":[stock.height,stock.width],"printable":[bottom,left,w,h]
    }))
}

/// Read only the configured default, never the first printer found. A list of
/// supported paper sizes without measured edges for the selected one is not
/// enough to predict an uncropped print.
fn read_page() -> Option<Value> {
    if printing_disabled() || !tools_available() {
        return None;
    }
    let server = local_server(&status(&["-H"])?)?;
    let default = status(&["-d"])?;
    let name = default.strip_prefix("system default destination:")?.trim();
    if !keyword(name) {
        return None;
    }
    let queues = cups::queues_at(&[server], false).ok()?;
    let q = queues.iter().find(|q| q.name == name)?;
    let device = status(&["-v", name])?;
    let uri = device.strip_prefix(&format!("device for {name}:"))?.trim();
    let catalog = cups::media_catalog(name);
    let key = catalog.default.as_deref()?;
    let stock = catalog.sizes.iter().find(|s| s.key == key)?;
    let margins = cups::paper_margins(name, key, stock.width, stock.height)?;
    snapshot(q, uri, stock, margins)
}

pub(super) fn page() -> super::Result<Value> {
    with_spooler(read_page).ok_or_else(|| super::other("a ready local printer with measured A4 margins is required"))
}

/// The engine has rendered the same landscape page as the confirmed preview.
/// Recheck after that potentially slow operation, before spending a ticket.
pub fn send(expected: &Value, job: &PrintJob, reserve: impl FnOnce() -> std::result::Result<(), &'static str>) -> Attempt {
    with_spooler(|| {
        submit_checked(
            expected,
            job,
            || read_page().ok_or(Failure::Offline),
            reserve,
            |pdf, settings| {
                if printing_disabled() {
                    return Err(Failure::Offline);
                }
                craft_print::submit_cancellable_with_receipt(pdf, settings, &mut |_, _| {}, &craft_print::Cancel::new()).map(drop).map_err(classify)
            },
        )
    })
}

// Keep native diagnostics and queue identifiers out of the child UI. Only
// a confirmed non-submission may offer the PDF action after an attempt.
fn classify(error: craft_print::submission::Failure) -> Failure {
    match error {
        craft_print::submission::Failure::NotSubmitted { .. } => Failure::Offline,
        craft_print::submission::Failure::OutcomeUnknown { .. } => Failure::Unknown,
    }
}

fn submit_checked(
    expected: &Value,
    job: &PrintJob,
    query: impl FnOnce() -> std::result::Result<Value, Failure>,
    reserve: impl FnOnce() -> std::result::Result<(), &'static str>,
    submit: impl FnOnce(&[u8], &craft_print::Job) -> Attempt,
) -> Attempt {
    let (w, h) = paper_size("a4").ok_or(Failure::Offline)?;
    if !job.landscape
        || job.paper != (h, w)
        || job.server.is_some()
        || job.copies != 1
        || job.printer.as_deref() != expected["printer"].as_str()
        || query()? != *expected
    {
        return Err(Failure::Changed);
    }
    let media = expected["media"].as_str().filter(|key| keyword(key)).ok_or(Failure::Changed)?;
    let settings = craft_print::Job {
        title: "tokapen".into(),
        printer: job.printer.clone(),
        copies: 1,
        duplex: Some(craft_print::Duplex::Off),
        scaling: craft_print::Scaling::Exact,
        options: vec![
            ("media".into(), media.into()),
            ("orientation-requested".into(), "4".into()),
            ("number-up".into(), "1".into()),
            ("job-sheets".into(), "none,none".into()),
        ],
        ..Default::default()
    };
    reserve().map_err(Failure::Blocked)?;
    submit(&job.pdf, &settings)
}

#[cfg(test)]
mod tests;
