use crate::anonymize::{SummaryRow, write_summaries};
use sessiontower_core::adapters::{ScanState, adapter, scan_file};
use sessiontower_core::model::AgentId;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let (mut count, mut megabytes, mut out) = (1000, 25_u64, None);
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--sessions" => count = value.parse::<usize>()?,
            "--large-mb" => megabytes = value.parse()?,
            "--out" => out = Some(PathBuf::from(value)),
            _ => return Err(format!("unknown option {flag}").into()),
        }
    }
    let out = out.ok_or("--out is required")?;
    if count == 0 {
        return Err("--sessions must be positive".into());
    }
    let large = megabytes
        .checked_mul(1024 * 1024)
        .ok_or("--large-mb is too large")?;
    if out.exists() && fs::read_dir(&out)?.next().is_some() {
        return Err(format!("{} must be empty", out.display()).into());
    }
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures");
    let mut templates = Vec::new();
    for id in AgentId::ALL {
        let source = fixtures.join(id.as_str()).join("v1");
        let reader = adapter(id);
        let mut files = reader.discover(&source);
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let mut template = None;
        for file in files {
            let mut state = ScanState::default();
            let offset = scan_file(reader, &file.path, 0, &mut state)?;
            if state.user_turns > 0
                && offset == file.size
                && !reader
                    .finish(&file, &state, &Default::default())
                    .is_subagent
            {
                template = Some((file.id, fs::read_to_string(file.path)?));
                break;
            }
        }
        templates.push(template.ok_or_else(|| format!("no usable {} fixture", id.as_str()))?);
        fs::create_dir_all(out.join(id.as_str()))?;
    }

    let mut agy_rows = Vec::new();
    for number in 0..count {
        let agent = AgentId::ALL[number % AgentId::ALL.len()];
        let home = out.join(agent.as_str());
        let (from, template) = &templates[number % templates.len()];
        let id = format!("c0470000-0000-4000-8000-{:012x}", number + 1);
        let path = match agent {
            AgentId::Claude => home
                .join("projects/C--work-corpus")
                .join(format!("{id}.jsonl")),
            AgentId::Codex => home
                .join("sessions/2026/12/01")
                .join(format!("rollout-2026-12-01T00-00-00-{id}.jsonl")),
            AgentId::Agy => {
                fs::create_dir_all(home.join("annotations"))?;
                fs::write(
                    home.join("annotations").join(format!("{id}.pbtxt")),
                    format!("title: \"Corpus {}\"\n", number + 1),
                )?;
                agy_rows.push(SummaryRow {
                    id: id.clone(),
                    title: format!("Corpus {}", number + 1),
                    uris: vec!["file:///work/corpus".into()],
                    parent: None,
                    depth: 0,
                });
                home.join("brain")
                    .join(&id)
                    .join(".system_generated/logs/transcript.jsonl")
            }
        };
        fs::create_dir_all(path.parent().unwrap())?;
        let mut dest = BufWriter::new(File::create(path)?);
        let transcript = template.replace(from, &id);
        dest.write_all(transcript.as_bytes())?;
        if number == 0 && large > transcript.len() as u64 {
            append_padding(&mut dest, large - transcript.len() as u64)?;
        }
        dest.flush()?;
    }
    write_summaries(&out.join("agy"), &agy_rows)?;
    eprintln!("wrote {count} fixture sessions to {}", out.display());
    Ok(())
}

fn append_padding(dest: &mut impl Write, mut missing: u64) -> std::io::Result<()> {
    let suffix = b"\"}]}}\n";
    let padding = [b'x'; 4096];
    for record in 0u64.. {
        let prefix = format!(
            r#"{{"type":"assistant","uuid":"cad40000-0000-4000-8000-{record:012x}","message":{{"content":[{{"type":"text","text":"{record} "#,
        );
        let overhead = (prefix.len() + suffix.len()) as u64;
        if missing <= overhead {
            break;
        }
        let count = (missing - overhead).min(padding.len() as u64) as usize;
        dest.write_all(prefix.as_bytes())?;
        dest.write_all(&padding[..count])?;
        dest.write_all(suffix)?;
        missing -= overhead + count as u64;
    }
    Ok(())
}
