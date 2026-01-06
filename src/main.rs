use std::{
    cell::OnceCell,
    collections::HashSet,
    fmt::{Debug, Display},
    io::{BufRead, BufReader, Read, stdout},
    ops::Not,
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    str::FromStr,
    sync::{LazyLock, mpsc},
    thread,
    time::Duration,
};

use clap::Parser;
use crossterm::{
    cursor::{self, MoveToNextLine, MoveToPreviousLine, MoveUp},
    execute,
    style::Print,
};
use regex::Regex;
use serde::Deserialize;
use tap::Pipe;

#[derive(Debug, Parser)]
struct CliArgs {
    #[arg(short)]
    input: String,
    #[arg(short)]
    output_folder: String,
}

#[derive(Debug)]
struct Title {
    title: String,
    main_feature: bool,
    index: usize,
    duration: String,
}

impl Title {
    fn regex() -> &'static Regex {
        static LOCK: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r#"\+ title (?<title>\d+):\s+(?:\+ (?<mainFeat>Main Feature)\s+)?\+ index (?<index>\d+)\s+\+ duration: (?<duration>\S+)"#,
            )
            .unwrap()
        });
        &*LOCK
    }
}

#[derive(Debug)]
struct HandBrakeScan {
    titles: Vec<Title>,
}

#[derive(Debug, Deserialize)]
struct Working {
    progress: f32,
}

#[derive(Debug, Deserialize)]
struct Progress {
    working: Option<Working>,
}

impl HandBrakeScan {
    fn scan(input: &str) -> Self {
        let scan_output = Command::new("HandBrakeCLI")
            .args(["-i", input, "-t", "0"])
            .output()
            .unwrap();
        let stdout = String::from_utf8(scan_output.stdout).unwrap();
        let stderr = String::from_utf8(scan_output.stderr).unwrap();

        let (titles,) = Title::regex()
            .captures_iter(&stderr)
            .fold((vec![],), |(mut v,), cap| {
                let t = Title {
                    title: cap.name("title").unwrap().as_str().to_string(),
                    main_feature: cap.name("mainFeat").is_some(),
                    index: cap.name("index").unwrap().as_str().parse().unwrap(),
                    duration: cap.name("duration").unwrap().as_str().to_string(),
                };
                v.push(t);
                (v,)
            });

        Self { titles }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli_args = CliArgs::parse();

    let scan = HandBrakeScan::scan(&cli_args.input);
    let len = scan.titles.len();

    let (tx, rx) = mpsc::channel();

    let input = cli_args.input.as_str();
    let output_folder = cli_args.output_folder.as_str();

    thread::scope(|scope| {
        let tx = tx;
        for title in scan.titles {
            let tx = tx.clone();
            scope.spawn(move || {
                let cmd = Command::new("HandBrakeCLI")
                    .arg("--json")
                    .args(["-i", input])
                    .args(["-e", "svt_av1"])
                    .args(["-E", "opus"])
                    .arg("-o")
                    .arg(format!("{}/{}.mp4", output_folder, title.title))
                    .stderr(Stdio::null())
                    .stdout(Stdio::piped())
                    .spawn()
                    .unwrap();

                let readr = BufReader::new(cmd.stdout.unwrap());
                let mut json = String::new();
                for line in readr.lines() {
                    let line = line.unwrap();
                    match line.trim_end() {
                        "Progress: {" => json = "{".to_string(),
                        "}" if json.is_empty().not() => {
                            json += "}";
                            tx.send((
                                title.index,
                                serde_json::from_str::<Progress>(&json).unwrap(),
                            ))
                            .unwrap();
                        }
                        x if json.is_empty().not() => json += x,
                        _ => {}
                    }
                }
            });
        }

        for _ in 0..len {
            println!()
        }

        while let Ok(t) = rx.recv() {
            dbg!(t);
            /*
            let m = len - i;
            execute!(
                stdout(),
                MoveToPreviousLine(m as u16),
                Print(format!("{t}\t{p}%")),
                MoveToNextLine(m as u16)
            )
            .unwrap();
            */
        }
    });

    Ok(())
}

struct HandBrakeCli {
    input: PathBuf,
    video_codec: VideoCodec,
    audio_codec: AudioCodec,
    title: Title,
}

impl HandBrakeCli {
    fn new(input: &str, title: Title) -> Self {
        let pb = PathBuf::from_str(input).unwrap();
        Self {
            input: pb,
            video_codec: VideoCodec::SvtAv1,
            audio_codec: AudioCodec::Opus,
            title,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum VideoCodec {
    SvtAv1,
}

impl Display for VideoCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let x = match self {
            Self::SvtAv1 => "svt_av1",
        };
        write!(f, "{x}")
    }
}

#[derive(Debug)]
enum AudioCodec {
    Opus,
}

impl Display for AudioCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let x = match self {
            Self::Opus => "opus",
        };
        write!(f, "{x}")
    }
}
