use std::io::{self, BufRead, BufReader, BufWriter, Write};

use heyawake_kit::rating;
use heyawake_kit::human::driver::RegionOptions;

pub(crate) fn run(args: &[String]) -> Result<i32, String> {
    let mut features = false;
    let mut region = RegionOptions::default();
    let mut operands = Vec::new();
    for arg in args {
        if region.parse(arg)? { continue; }
        match arg.as_str() {
            "--features" => features = true,
            _ => operands.push(arg.as_str()),
        }
    }
    let mut stdout = BufWriter::new(io::stdout().lock());
    match operands.as_slice() {
        ["--tsv", path] => {
            let input: Box<dyn BufRead> = if *path == "-" {
                Box::new(io::stdin().lock())
            } else {
                Box::new(BufReader::new(
                    std::fs::File::open(path).map_err(|e| e.to_string())?,
                ))
            };
            let mut lines = input.lines();
            let header = lines
                .next()
                .ok_or("rate: TSV が空です")?
                .map_err(|e| e.to_string())?;
            let index = |name| {
                header
                    .split('\t')
                    .position(|column| column == name)
                    .ok_or_else(|| format!("rate: TSV に {name} 欄がありません"))
            };
            let (id_col, code_col) = (index("id")?, index("code")?);
            for (number, line) in lines.enumerate() {
                let line = line.map_err(|e| e.to_string())?;
                let columns: Vec<_> = line.split('\t').collect();
                let (Some(id), Some(code)) = (columns.get(id_col), columns.get(code_col)) else {
                    return Err(format!(
                        "rate: TSV {} 行目には id と code が必要です",
                        number + 2
                    ));
                };
                let board = heyawake_kit::puzzlink::decode_url(code.trim())
                    .map_err(|error| format!("rate: TSV {} 行目: {error}", number + 2))?;
                write_row(&board, Some(id), features, region, &mut stdout)?;
            }
        }
        [source] => write_row(&super::read_problem(source)?, None, features, region, &mut stdout)?,
        _ => {
            return Err("usage: heyawake rate <problem> | rate --tsv <file|-> [--features]".into())
        }
    }
    stdout.flush().map_err(|error| error.to_string())?;
    Ok(0)
}

fn write_row(
    board: &heyawake_kit::board::Board,
    id: Option<&str>,
    features: bool,
    region: RegionOptions,
    mut output: impl Write,
) -> Result<(), String> {
    writeln!(output, "{}", rating::rate_with_region(board, region)?.json(id, features))
        .map_err(|error| error.to_string())
}
