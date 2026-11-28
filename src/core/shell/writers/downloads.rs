//! What `curl` and `wget` save, and under which names.

use super::super::command::{parse, strings};
use super::super::paths::located;

/// The file name a URL is saved under: its path's last segment.
fn url_name(url: &str) -> Option<&str> {
    let url = url.split(['?', '#']).next().unwrap_or(url);
    let path = url.split_once("://").map_or(url, |(_, rest)| rest);
    let name = path.rsplit_once('/')?.1;
    (!name.is_empty()).then_some(name)
}

/// What `curl` saves: `-o`, `-D`, `-c` and the like, or with `-O` each
/// URL's file name; under `--output-dir`.
pub(super) fn curl(args: &[String]) -> Vec<String> {
    let parsed = parse(
        args,
        "AbcCdDeEFHKmorTuUwxXyYzQPt",
        &[
            "output",
            "dump-header",
            "cookie-jar",
            "cookie",
            "data",
            "data-raw",
            "data-binary",
            "data-urlencode",
            "form",
            "header",
            "user-agent",
            "user",
            "proxy",
            "request",
            "referer",
            "url",
            "max-time",
            "connect-timeout",
            "retry",
            "config",
            "cert",
            "key",
            "cacert",
            "output-dir",
            "write-out",
            "trace",
            "trace-ascii",
            "stderr",
            "libcurl",
            "etag-save",
            "range",
            "upload-file",
            "time-cond",
            "resolve",
            "limit-rate",
            "json",
        ],
    );
    let dir = parsed
        .values(&["output-dir"])
        .last()
        .copied()
        .unwrap_or_default();
    let mut written: Vec<String> = parsed
        .values(&["o", "output"])
        .into_iter()
        .map(|path| located(Some(dir), path))
        .collect();
    written.extend(strings(parsed.values(&[
        "D",
        "dump-header",
        "c",
        "cookie-jar",
        "trace",
        "trace-ascii",
        "stderr",
        "libcurl",
        "etag-save",
    ])));
    if parsed.has(&["O", "remote-name", "remote-name-all"]) {
        let urls = parsed
            .operands
            .iter()
            .copied()
            .chain(parsed.values(&["url"]));
        written.extend(
            urls.filter_map(url_name)
                .map(|name| located(Some(dir), name)),
        );
    }
    written
}

/// What `wget` saves: `-O`, its logs, or each URL's file name under `-P`.
pub(super) fn wget(args: &[String]) -> Vec<String> {
    let parsed = parse(
        args,
        "OoaPeiBtTwQUDlARIXn",
        &[
            "output-document",
            "output-file",
            "append-output",
            "directory-prefix",
            "execute",
            "input-file",
            "base",
            "tries",
            "timeout",
            "wait",
            "quota",
            "user-agent",
            "domains",
            "level",
            "accept",
            "reject",
            "header",
            "user",
            "password",
            "post-data",
            "post-file",
            "referer",
            "save-cookies",
            "load-cookies",
        ],
    );
    let mut written =
        strings(parsed.values(&["o", "output-file", "a", "append-output", "save-cookies"]));
    if parsed.has(&["spider"]) {
        return written;
    }
    let documents = parsed.values(&["O", "output-document"]);
    if !documents.is_empty() {
        written.extend(strings(documents));
        return written;
    }
    let dir = parsed
        .values(&["P", "directory-prefix"])
        .last()
        .copied()
        .unwrap_or_default();
    if parsed.has(&["r", "recursive", "m", "mirror"]) {
        written.push(if dir.is_empty() { "." } else { dir }.to_string());
    } else {
        written.extend(
            parsed
                .operands
                .iter()
                .map(|url| located(Some(dir), url_name(url).unwrap_or("index.html"))),
        );
    }
    written
}
