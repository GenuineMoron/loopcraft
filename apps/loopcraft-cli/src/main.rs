//! `loopcraft-cli`: LoopCraft without a window.

use std::io::{BufReader, Write};

use loopcraft_audiofile::{WavFormat, decode, encode_wav};
use loopcraft_automation::{Backend, Bridge, Headless, serve};
use loopcraft_engine::{COMMANDS, Session};
use serde_json::{Value, json};

const USAGE: &str = "\
loopcraft-cli: LoopCraft without a window

usage:
  loopcraft-cli commands [--json]
      List every command with its parameters.
  loopcraft-cli info <project | --demo>
      Print a project's state as JSON.
  loopcraft-cli run [project | --demo] [-c '<command> [json params]']... [--script file] [--save [path]]
      Run commands on a project (a new one when none is given). A script holds one
      '<command> [json params]' per line. Results are printed as JSON lines.
  loopcraft-cli render <project | --demo> -o <out.wav | out.flac> [--bits 16|24|32] [--rate hz] [--mode song|pattern] [--tail seconds]
      Render to a WAV file, or to a lossless FLAC file (16 or 24 bits) when the output ends in .flac.
  loopcraft-cli convert <audio file> <out.wav> [--bits 16|24|32]
      Decode WAV, AIFF, FLAC, MP3, Ogg Vorbis, AAC/M4A, ALAC or CAF and write WAV.
  loopcraft-cli mcp [project | --demo] [--bridge <port>]
      Serve the Model Context Protocol on stdio: headless, or bridged to a running
      app started with `loopcraft --control <port>` (adds the UI tools).
  loopcraft-cli control <port> <method> [json params]
      Send one control-channel request to a running app and print the reply.
  loopcraft-cli --version
      Print the version.
";

/// Positional arguments and `--flag [value]` options, in order.
struct Args {
    positional: Vec<String>,
    options: Vec<(String, Option<String>)>,
}

impl Args {
    /// `valued` lists the options that take a value.
    fn parse(args: impl Iterator<Item = String>, valued: &[&str]) -> Result<Self, String> {
        let mut out = Args { positional: Vec::new(), options: Vec::new() };
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            if !arg.starts_with('-') {
                out.positional.push(arg);
            } else if valued.contains(&arg.as_str()) {
                let value = args.next().ok_or_else(|| format!("{arg} needs a value"))?;
                out.options.push((arg, Some(value)));
            } else if arg == "--save" {
                // Optional value: the next argument unless it is another option.
                let value = args.next_if(|next| !next.starts_with('-'));
                out.options.push((arg, value));
            } else {
                out.options.push((arg, None));
            }
        }
        Ok(out)
    }

    fn has(&self, name: &str) -> bool {
        self.options.iter().any(|(n, _)| n == name)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.options.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.as_deref())
    }

    fn number(&self, name: &str) -> Result<Option<f64>, String> {
        self.value(name).map(|v| v.parse::<f64>().map_err(|_| format!("{name} needs a number, not '{v}'"))).transpose()
    }
}

/// The session a subcommand works on: `--demo`, a project file, or a new project.
fn open(args: &Args) -> Result<Session, String> {
    let mut session = Session::default();
    if args.has("--demo") {
        session.execute("file.openDemo", &json!({})).map_err(|e| e.to_string())?;
    } else if let Some(path) = args.positional.first() {
        let opened = session.execute("file.open", &json!({"path": path})).map_err(|e| e.to_string())?;
        for warning in opened["warnings"].as_array().into_iter().flatten() {
            eprintln!("warning: {}", warning.as_str().unwrap_or_default());
        }
    }
    Ok(session)
}

/// `<command> [json params]` → (command, params).
fn parse_command(line: &str) -> Result<(&str, Value), String> {
    let (id, rest) = line.trim().split_once(char::is_whitespace).unwrap_or((line.trim(), ""));
    let params = if rest.trim().is_empty() { json!({}) } else { serde_json::from_str(rest).map_err(|e| format!("{id}: parameters are not JSON: {e}"))? };
    Ok((id, params))
}

fn run(mut argv: impl Iterator<Item = String>) -> Result<(), String> {
    let sub = argv.next().unwrap_or_default();
    match sub.as_str() {
        "commands" => {
            let args = Args::parse(argv, &[])?;
            if args.has("--json") {
                println!("{}", Session::default().control("engine.commands", &Value::Null).and_then(Result::ok).unwrap_or_default());
            } else {
                for c in COMMANDS.iter() {
                    println!("{:<22} {:<28} {}", c.id, c.label, c.params);
                }
            }
        }
        "info" => println!("{:#}", open(&Args::parse(argv, &[])?)?.inspect()),
        "run" => {
            let args = Args::parse(argv, &["-c", "--script"])?;
            let mut session = open(&args)?;
            let mut lines = Vec::new();
            for (name, value) in &args.options {
                match (name.as_str(), value) {
                    ("-c", Some(line)) => lines.push(line.clone()),
                    ("--script", Some(path)) => {
                        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
                        lines.extend(text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string));
                    }
                    _ => {}
                }
            }
            for line in &lines {
                let (id, params) = parse_command(line)?;
                let result = session.execute(id, &params).map_err(|e| format!("{id}: {e}"))?;
                println!("{}", json!({"command": id, "result": result}));
            }
            if args.has("--save") {
                let saved = session.execute("file.save", &json!({"path": args.value("--save")})).map_err(|e| e.to_string())?;
                println!("{}", json!({"command": "file.save", "result": saved}));
            }
        }
        "render" => {
            let args = Args::parse(argv, &["-o", "--bits", "--rate", "--mode", "--tail"])?;
            let out = args.value("-o").ok_or("render needs -o <out.wav | out.flac>")?;
            let command = if out.to_ascii_lowercase().ends_with(".flac") { "file.exportFlac" } else { "file.export" };
            let params = json!({"path": out, "bits": args.number("--bits")?, "sample_rate": args.number("--rate")?, "mode": args.value("--mode"), "tail": args.number("--tail")?});
            println!("{}", open(&args)?.execute(command, &params).map_err(|e| e.to_string())?);
        }
        "convert" => {
            let args = Args::parse(argv, &["--bits"])?;
            let [input, output] = &args.positional[..] else { return Err("convert needs <audio file> <out.wav>".into()) };
            let format = match args.number("--bits")? {
                None => WavFormat::default(),
                Some(bits) => WavFormat::from_bits(bits as u64).ok_or("--bits must be 16, 24 or 32")?,
            };
            let ext = std::path::Path::new(input).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
            let audio = decode(std::fs::read(input).map_err(|e| format!("{input}: {e}"))?, ext.as_deref()).map_err(|e| format!("{input}: {e}"))?;
            std::fs::write(output, encode_wav(&audio, format)).map_err(|e| format!("{output}: {e}"))?;
            println!("{}", json!({"path": output, "sample_rate": audio.sample_rate, "channels": audio.channels.len(), "frames": audio.frames()}));
        }
        "mcp" => {
            let args = Args::parse(argv, &["--bridge"])?;
            let mut backend: Box<dyn Backend> = match args.number("--bridge")? {
                Some(port) => Box::new(
                    Bridge::connect(port as u16)
                        .map_err(|e| format!("cannot reach the app on port {port}: {e} (start it with `loopcraft --control {port}`)"))?,
                ),
                None => Box::new(Headless(open(&args)?)),
            };
            serve(backend.as_mut(), BufReader::new(std::io::stdin()), std::io::stdout()).map_err(|e| e.to_string())?;
        }
        "control" => {
            let args = Args::parse(argv, &[])?;
            let [port, method, rest @ ..] = &args.positional[..] else { return Err("control needs <port> <method> [json params]".into()) };
            let port: u16 = port.parse().map_err(|_| format!("'{port}' is not a port"))?;
            let params = rest.first().map_or(Ok(json!({})), |p| serde_json::from_str(p).map_err(|e| format!("parameters are not JSON: {e}")))?;
            let result = Bridge::connect(port).map_err(|e| format!("cannot reach the app on port {port}: {e}"))?.call(method, &params)?;
            println!("{result}");
        }
        "" | "help" | "-h" | "--help" => print!("{USAGE}"),
        "-V" | "--version" => println!("loopcraft-cli {}", env!("CARGO_PKG_VERSION")),
        other => return Err(format!("unknown subcommand '{other}'\n\n{USAGE}")),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run(std::env::args().skip(1)) {
        // A closed stdout (piping into `head`) is not worth a second error.
        let _ = writeln!(std::io::stderr(), "loopcraft-cli: {e}");
        std::process::exit(1);
    }
}
