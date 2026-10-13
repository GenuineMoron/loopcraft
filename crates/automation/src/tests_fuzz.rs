//! The MCP server reads whatever a client writes. Nothing a client can write ends the session or
//! makes the server answer with something that is not JSON-RPC.

use super::*;

/// Lines no well-behaved client sends.
fn hostile() -> Vec<Vec<u8>> {
    let call = |arguments: &str| format!(r#"{{"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {{"name": "execute", "arguments": {arguments}}}}}"#);
    let mut lines: Vec<Vec<u8>> = [
        "{",
        "}",
        "null",
        "42",
        "\"text\"",
        "[]",
        "[1, 2, 3]",
        "{}",
        r#"{"id": 1}"#,
        r#"{"id": null, "method": "ping"}"#,
        r#"{"id": {"deep": [1]}, "method": 7}"#,
        r#"{"id": 1, "method": "no/such"}"#,
        r#"{"id": 1, "method": "tools/call"}"#,
        r#"{"id": 1, "method": "tools/call", "params": 5}"#,
        r#"{"id": 1, "method": "tools/call", "params": {"name": 5, "arguments": "none"}}"#,
        r#"{"id": 1, "method": "tools/call", "params": {"name": "no_such_tool"}}"#,
        r#"{"id": 1, "method": "tools/call", "params": {"name": "ui_click", "arguments": {"id": "rack.0.step4"}}}"#,
        r#"{"id": 1, "method": "initialize", "params": {"protocolVersion": 9}}"#,
        r#"{"id": 1e400, "method": "ping"}"#,
        r#"{"id": 1, "id": 2, "method": "ping"}"#,
        "\u{feff}{\"id\": 1, \"method\": \"ping\"}",
        "   \t  ",
    ]
    .into_iter()
    .map(|line| line.as_bytes().to_vec())
    .collect();
    for arguments in [
        "null",
        "[]",
        r#"{"command": 5}"#,
        r#"{"command": "no.such"}"#,
        r#"{"command": "channel.set", "params": "loud"}"#,
        r#"{"command": "channel.set", "params": {"channel": -1, "volume": 1e308}}"#,
        r#"{"command": "note.edit", "params": {"dstart": 1e308, "dlen": -1e308}}"#,
        r#"{"command": "file.open", "params": {"path": ""}}"#,
        r#"{"command": "transport.tempo", "params": {"bpm": "fast"}}"#,
    ] {
        lines.push(call(arguments).into_bytes());
    }
    // Bytes that are no text, a line nested deeper than any parser follows, and one that is very long.
    lines.extend([
        vec![0xff, 0xfe, 0x00, 0x80],
        b"\xc3\x28 {\"id\": 1}".to_vec(),
        "[".repeat(100_000).into_bytes(),
        format!(r#"{{"id": 1, "method": "{}"}}"#, "x".repeat(1 << 20)).into_bytes(),
    ]);
    lines
}

#[test]
fn no_line_ends_the_session_or_gets_an_answer_that_is_not_json_rpc() {
    let mut backend = Headless(Session::default());
    let before = backend.0.project.clone();
    let lines = hostile();
    // Every line alone, then all of them in one stream with a well-formed call at its end.
    let ping = br#"{"jsonrpc": "2.0", "id": "last", "method": "ping"}"#.to_vec();
    let stream = [lines.join(&b'\n'), b"\r\n\n".to_vec(), ping.clone()].concat();
    for input in lines.iter().chain([&stream]) {
        let mut out = Vec::new();
        serve(&mut backend, &input[..], &mut out).unwrap_or_else(|e| panic!("{}: {e}", String::from_utf8_lossy(input).chars().take(80).collect::<String>()));
        let replies: Vec<Value> = out.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()).map(|line| serde_json::from_slice(line).unwrap()).collect();
        for reply in &replies {
            assert!(reply["jsonrpc"] == "2.0" && (reply.get("result").is_some() != reply.get("error").is_some()), "{reply}");
        }
        if input == &stream {
            assert_eq!(
                replies.last().map(|reply| (&reply["id"], &reply["result"])),
                Some((&json!("last"), &json!({}))),
                "the session goes on to the last line"
            );
        }
    }
    let now = &backend.0.project;
    assert!(
        (now.tempo, &now.channels, &now.mixer) == (before.tempo, &before.channels, &before.mixer)
            && now.patterns.iter().all(|p| p.notes.values().all(Vec::is_empty)),
        "none of it changed a thing"
    );
}
