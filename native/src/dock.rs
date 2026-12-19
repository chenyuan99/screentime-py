//! Ask the existing QuickShell host for a batch of app identities. An absent
//! host, incompatible result or timeout simply leaves the XDG fallback in use.
use crate::apps::App;
use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::Duration,
};

pub fn lookup(ids: &[&str]) -> Option<Vec<App>> {
    let runtime = PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?);
    if !runtime.is_absolute() || ids.is_empty() || ids.len() > 512 {
        return None;
    }
    let request = serde_json::to_vec(ids).ok()?;
    if request.len() > 65536 {
        return None;
    }
    let socket = UnixStream::connect(runtime.join("screentime-dock-v1.sock")).ok()?;
    exchange(socket, &request, ids.len())
}

fn exchange(mut socket: UnixStream, request: &[u8], count: usize) -> Option<Vec<App>> {
    let timeout = Some(Duration::from_millis(150));
    socket.set_read_timeout(timeout).ok()?;
    socket.set_write_timeout(timeout).ok()?;
    socket.write_all(request).ok()?;
    socket.write_all(b"\n").ok()?;
    let mut reply = Vec::new();
    BufReader::new(socket.take(1024 * 1024))
        .read_until(b'\n', &mut reply)
        .ok()?;
    let apps: Vec<App> = serde_json::from_slice(&reply).ok()?;
    (apps.len() == count).then_some(apps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_must_match_the_batch() {
        for (response, ok) in [
            (
                r#"[{"id":"example","name":"Example","icons":["sample"]}]"#,
                true,
            ),
            ("[]", false),
            ("invalid", false),
            ("[null]", false),
        ] {
            let (client, mut server) = UnixStream::pair().unwrap();
            writeln!(server, "{response}").unwrap();
            let reply = exchange(client, br#"["sample"]"#, 1);
            assert_eq!(reply.is_some(), ok);
            let mut line = String::new();
            BufReader::new(server).read_line(&mut line).unwrap();
            assert_eq!(line, "[\"sample\"]\n");
        }
    }
}
