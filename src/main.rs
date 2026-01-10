use std::{
    fmt::{Debug, Display},
    fs,
    path::PathBuf,
    process::Command,
    str::FromStr,
    sync::LazyLock,
};

use clap::Parser;
use regex::Regex;
use serde::Deserialize;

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

    let input = cli_args.input.as_str();
    let output_folder = cli_args.output_folder.as_str();

    if !matches!(fs::exists(output_folder), Ok(true)) {
        std::fs::create_dir(output_folder).unwrap();
    }

    for title in scan.titles.into_iter() {
        let mut cmd = Command::new("HandBrakeCLI");
        let cmd = cmd
            .arg("--json")
            .args(["-i", input])
            .args(["-e", "svt_av1"])
            .args(["-E", "opus"])
            .arg("-o")
            .arg(format!("{}/{}.mp4", output_folder, title.title));
        let cmd_txt = format!(
            "{} {}",
            cmd.get_program().to_str().unwrap(),
            cmd.get_args()
                .map(|s| s.to_str().unwrap().to_string())
                .fold(String::new(), |acc, s| format!("{acc} {s}"))
        );
        cmd.status()
            .expect(format!("Error in command: {cmd_txt}").as_str());
    }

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
